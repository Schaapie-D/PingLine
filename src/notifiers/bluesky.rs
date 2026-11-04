use std::error::Error;
use std::io::{self, Write};

use chrono::{DateTime, Utc};
use crossterm::style::Stylize;

use crate::notification_manager::{Notification, Notifier, read_string, write_string};
use crate::parsers::RSS2Parser;
use crate::parsers::rss2_parser::RSS2Entry;

pub struct BlueskyNotifier {
    id: String,
    account_handle: String,

    last_post_guid: String,

    parser: RSS2Parser
}
impl Notifier for BlueskyNotifier {
    fn new(id: &str) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        loop {
            print!("Account handle: ");
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;

            let handle = input.trim().trim_start_matches('@').to_string();
            if handle.is_empty() {
                continue;
            }

            let rss_url = format!("https://bsky.app/profile/{}/rss", handle);

            match reqwest::blocking::get(&rss_url) {
                Ok(response) if response.status().is_success() => response,
                _ => {
                    println!("{}", format!("Failed to get data from {}. Please check for typos.", &rss_url).red());
                    continue;
                }
            };
            
            return Ok(Box::new(Self {
                id: id.to_string(),
                account_handle: handle,

                last_post_guid: "f".to_string(),

                parser: RSS2Parser::new(&rss_url)?
            }));
        }
    }

    fn new_from_save(notifier_id: &str, reader: &mut dyn std::io::Read) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        let mut reader = reader;

        let account_handle = read_string(&mut reader)?;
        let rss_url = read_string(&mut reader)?;

        Ok(Box::new(Self {
            id: notifier_id.to_string(),
            account_handle,

            last_post_guid: "f".to_string(),

            parser: RSS2Parser::new(&rss_url)?
        }))
    }

    fn append_save_info(&self, writer: &mut dyn std::io::Write) -> Result<(), Box<dyn Error>> {
        let mut writer = writer;

        write_string(&mut writer, &self.notifier_type_name())?;
        write_string(&mut writer, &self.notifier_id())?;

        write_string(&mut writer, &self.account_handle)?;
        write_string(&mut writer, &self.parser.url)?;

        Ok(())
    }

    fn notifier_type_name(&self) -> String {
        String::from("bluesky")
    }

    fn notifier_id(&self) -> String {
        self.id.clone()
    }

    fn terminal_color(&self) -> colored::Color {
        colored::Color::Cyan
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
impl BlueskyNotifier {
    fn process_item(&self, entry: &RSS2Entry) -> Notification {
        let description = match &entry.description {
            Some(description) => description,
            _ => "No Content"
        };

        let time = match &entry.publication_date {
            Some(time) => time.clone(),
            _ => DateTime::<Utc>::MIN_UTC
        };

        Notification {
            message: format!("@{} posted \"{}\"", &self.account_handle, description),
            sender_id: self.id.clone(),
            image_source_url: get_main_image_url(entry),
            image_height: Some(30),
            go_to_link: Some(entry.link.clone()),
            time
        }
    }
}

fn get_main_image_url(item: &RSS2Entry) -> Option<String> {
    let post_url = url::Url::parse(&item.link).ok()?;
    let post_id = post_url.path_segments()?.last()?;

    let handle = post_url.path_segments()?.nth(1)?;

    let client = reqwest::blocking::Client::new();

    let did: serde_json::Value = client.get("https://public.api.bsky.app/xrpc/com.atproto.identity.resolveHandle")
        .query(&[("handle", handle)])
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;

    let did = did.get("did")?.as_str()?;

    let at_uri = format!("at://{}/app.bsky.feed.post/{}", did, post_id);

    let response: serde_json::Value = client.get("https://public.api.bsky.app/xrpc/app.bsky.feed.getPostThread")
        .query(&[("uri", at_uri.as_str()), ("depth", "0")])
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;

    let embed = response.pointer("/thread/post/embed")?;

    if let Some(image) = embed.pointer("/images/0/fullsize").and_then(|v| v.as_str()) {
        return Some(image.to_string());
    }

    if let Some(image) = embed.pointer("/media/images/0/fullsize").and_then(|v| v.as_str()) {
        return Some(image.to_string());
    }

    embed.pointer("/external/thumb")
        .and_then(|v| v.as_str())
        .map(String::from)
}