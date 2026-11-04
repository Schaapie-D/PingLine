use std::error::Error;
use std::io::{self, Write};

use chrono::{DateTime, Utc};
use crossterm::style::Stylize;
use scraper::{Html, Selector};

use crate::notification_manager::{Notification, Notifier, read_string, write_string};
use crate::parsers::RSS2Parser;
use crate::parsers::rss2_parser::RSS2Entry;

pub struct TumblrNotifier {
    id: String,
    blog_name: String,

    last_post_guid: String,

    parser: RSS2Parser
}
impl Notifier for TumblrNotifier {
    fn new(id: &str) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        loop {
            print!("Blog handle: ");
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;

            let handle = input.trim().trim_start_matches('@').to_string();
            if handle.is_empty() {
                continue;
            }

            let rss_url = format!("https://{}.tumblr.com/rss", handle);

            match reqwest::blocking::get(&rss_url) {
                Ok(response) if response.status().is_success() => response,
                _ => {
                    println!("{}", format!("Failed to get data from {}. Please check for typos.", &rss_url).red());
                    continue;
                }
            };
            
            return Ok(Box::new(Self {
                id: id.to_string(),
                blog_name: handle,

                last_post_guid: "f".to_string(),

                parser: RSS2Parser::new(&rss_url)?
            }));
        }
    }

    fn new_from_save(notifier_id: &str, reader: &mut dyn std::io::Read) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        let mut reader = reader;

        let blog_name = read_string(&mut reader)?;
        let rss_url = read_string(&mut reader)?;

        Ok(Box::new(Self {
            id: notifier_id.to_string(),
            blog_name,

            last_post_guid: "f".to_string(),

            parser: RSS2Parser::new(&rss_url)?
        }))
    }

    fn append_save_info(&self, writer: &mut dyn std::io::Write) -> Result<(), Box<dyn Error>> {
        let mut writer = writer;

        write_string(&mut writer, &self.notifier_type_name())?;
        write_string(&mut writer, &self.notifier_id())?;

        write_string(&mut writer, &self.blog_name)?;
        write_string(&mut writer, &self.parser.url)?;

        Ok(())
    }

    fn notifier_type_name(&self) -> String {
        String::from("tumblr")
    }

    fn notifier_id(&self) -> String {
        self.id.clone()
    }

    fn terminal_color(&self) -> colored::Color {
        colored::Color::Magenta
    }

    fn process(&mut self) -> Vec<crate::notification_manager::Notification> {
        let Ok(items) = self.parser.get_and_parse_feed() else {
            return Vec::new();
        };
        let Some(first_item) = items.first() else {
            return Vec::new();
        };

        let newest_guid = &first_item.guid;
        let mut notifications = Vec::new();

        if &self.last_post_guid == "f" {
            notifications.push(self.process_item(first_item));
            self.last_post_guid = newest_guid.clone();
            return notifications;
        }

        for item in &items {
            if &item.guid == &self.last_post_guid {
                break;
            }

            notifications.push(self.process_item(item));
        }

        self.last_post_guid = newest_guid.clone();
        return notifications;
    }
}
impl TumblrNotifier {
    fn process_item(&self, entry: &RSS2Entry) -> Notification {
        let title = match &entry.title {
            Some(title) => title,
            _ => "No Content"
        };

        let time = match &entry.publication_date {
            Some(time) => time.clone(),
            _ => DateTime::<Utc>::MIN_UTC
        };

        Notification {
            message: format!("@{} posted \"{}\"", &self.blog_name, title),
            sender_id: self.id.clone(),
            image_source_url: get_main_image_url(entry.description.as_deref()),
            image_height: Some(30),
            go_to_link: Some(entry.link.clone()),
            time
        }
    }
}

fn get_main_image_url(description: Option<&str>) -> Option<String> {
    let Some(description) = description else {
        return None;
    };
    if description.trim().is_empty() {
        return None;
    }

    let document = Html::parse_fragment(description);
    let selector = Selector::parse("img[src]").ok()?;

    document
        .select(&selector)
        .next()
        .and_then(|img| img.value().attr("src"))
        .filter(|url| !url.trim().is_empty())
        .map(String::from)
}