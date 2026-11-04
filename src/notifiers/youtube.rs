use std::error::Error;
use std::io::{self, Write};

use crossterm::style::Stylize;

use crate::notification_manager::{Notification, Notifier, read_string, write_string};
use crate::parsers::Atom1Parser;
use crate::parsers::atom1_parser::Atom1Entry;

pub struct YoutubeNotifier {
    id: String,
    channel_id: String,

    last_post_id: String,

    parser: Atom1Parser
}
impl Notifier for YoutubeNotifier {
    fn new(id: &str) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        loop {
            println!("Channel ids look like UCcbrIFo2wZPvXPxJ1BCS5lQ");
            print!("Channel id: ");
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;

            let channel_id = input.trim().to_string();
            if channel_id.is_empty() {
                continue;
            }

            let rss_url = format!("https://www.youtube.com/feeds/videos.xml?channel_id={}", channel_id);

            match reqwest::blocking::get(&rss_url) {
                Ok(response) if response.status().is_success() => response,
                _ => {
                    println!("{}", format!("Failed to get data from {}. Please check for typos.", &rss_url).red());
                    continue;
                }
            };
            
            return Ok(Box::new(Self {
                id: id.to_string(),
                channel_id,

                last_post_id: "f".to_string(),

                parser: Atom1Parser::new(&rss_url)?
            }));
        }
    }

    fn new_from_save(notifier_id: &str, reader: &mut dyn std::io::Read) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        let mut reader = reader;

        let channel_id = read_string(&mut reader)?;
        let atom_url = read_string(&mut reader)?;

        Ok(Box::new(Self {
            id: notifier_id.to_string(),
            channel_id,

            last_post_id: "f".to_string(),

            parser: Atom1Parser::new(&atom_url)?
        }))
    }

    fn append_save_info(&self, writer: &mut dyn std::io::Write) -> Result<(), Box<dyn Error>> {
        let mut writer = writer;

        write_string(&mut writer, &self.notifier_type_name())?;
        write_string(&mut writer, &self.notifier_id())?;

        write_string(&mut writer, &self.channel_id)?;
        write_string(&mut writer, &self.parser.url)?;

        Ok(())
    }

    fn notifier_type_name(&self) -> String {
        String::from("youtube")
    }

    fn notifier_id(&self) -> String {
        self.id.clone()
    }

    fn terminal_color(&self) -> colored::Color {
        colored::Color::Red
    }

    fn process(&mut self) -> Vec<crate::notification_manager::Notification> {
        let Ok(items) = self.parser.get_and_parse_feed() else {
            return Vec::new();
        };
        let Some(first_item) = items.first() else {
            return Vec::new();
        };

        let newest_guid = &first_item.id;
        let mut notifications = Vec::new();

        if &self.last_post_id == "f" {
            notifications.push(self.process_item(first_item));
            self.last_post_id = newest_guid.clone();
            return notifications;
        }

        for item in &items {
            if &item.id == &self.last_post_id {
                break;
            }

            notifications.push(self.process_item(item));
        }

        self.last_post_id = newest_guid.clone();
        return notifications;
    }
}
impl YoutubeNotifier {
    fn process_item(&self, entry: &Atom1Entry) -> Notification {
        let author_name = entry.author_name
            .as_deref()
            .or(self.parser.author_name.as_deref())
            .unwrap_or("No author");

        let image_source_url = &entry.id
            .split(':').nth(2)
            .map(|s| format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", s));

        Notification {
            message: format!("{} uploaded \"{}\"", &author_name, &entry.title),
            sender_id: self.id.clone(),
            image_source_url: image_source_url.clone(),
            image_height: Some(20),
            go_to_link: entry.link.clone(),
            time: entry.published.into()
        }
    }
}