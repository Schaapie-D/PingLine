use std::error::Error;

use chrono::{DateTime, Utc};
use reqwest::blocking::Client;
use roxmltree::{Document, Node};

const MEDIA_NAMESPACE: &str = "http://search.yahoo.com/mrss/";

pub struct RSS2Entry {
    pub guid: String,
    pub title: Option<String>,
    pub link: String,
    pub description: Option<String>,
    pub publication_date: Option<DateTime<Utc>>,
    pub image_url: Option<String>,

    pub raw: String
}

pub struct RSS2Parser {
    pub url: String,

    pub channel_title: Option<String>,
    pub channel_link: Option<String>,
    pub channel_description: Option<String>,
    pub channel_image_url: Option<String>,

    client: Client
}
impl RSS2Parser {
    pub fn new(url: &str) -> Result<Self, reqwest::Error> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .user_agent("PingLine/1.0.0 (+https://github.com/Schaapie-D2/PingLine)")
            .build()?;

        Ok(Self {
            url: url.to_string(),

            channel_title: None,
            channel_link: None,
            channel_description: None,
            channel_image_url: None,

            client
        })
    }

    pub fn get_and_parse_feed(&mut self) -> Result<Vec<RSS2Entry>, Box<dyn Error>> {
        let response = self.client.get(&self.url)
            .header("Accept", "application/rss+xml, application/xml")
            .send()?
            .error_for_status()?;

        let xml = response.text()?;
        self.parse_feed(&xml)
    }

    pub fn parse_feed(&mut self, feed_xml: &str) -> Result<Vec<RSS2Entry>, Box<dyn Error>> {
        let document = Document::parse(feed_xml)?;
        let root = document.root_element();

        let channel = child(&root, "channel")
            .expect("Invalid RSS 2.0 xml structure. Missing channel.");

        self.channel_title = Some(
            child_text(&channel, "title")
                .expect("Channel does not have a title")
        );
        self.channel_link = Some(
            child_text(&channel, "link")
                .expect("Channel does not have a link")
        );
        self.channel_description = Some(
            child_text(&channel, "description")
                .expect("Channel does not have a description")
        );

        self.channel_image_url = child(&channel, "image")
            .and_then(|image| child_text(&image, "url"));

        let mut entries = Vec::new();

        for item in channel.children().filter(|node| {
            node.is_element() && node.tag_name().name() == "item"
        }) {
            entries.push(self.parse_item(item, feed_xml)?);
        }

        entries.sort_by(|a, b| b.publication_date.cmp(&a.publication_date));

        Ok(entries)
    }

    fn parse_item(&self, item: Node, xml: &str) -> Result<RSS2Entry, Box<dyn Error>> {
        let guid = child_text(&item, "guid")
            .or_else(|| child_text(&item, "link"))
            .ok_or("Entry missing guid/link")?;

        let title = child_text(&item, "title");

        let link = child_text(&item, "link")
            .ok_or("Entry missing link")?;

        let description = child_text(&item, "description");

        let publication_date = child_text(&item, "pubDate")
            .and_then(|date| DateTime::parse_from_rfc3339(&date).ok().map(|dt| dt.with_timezone(&Utc)));

        let image_url = item.children()
            .find(|n| n.is_element() && n.tag_name().namespace() == Some(MEDIA_NAMESPACE) && n.tag_name().name() == "content")
            .or_else(|| item.children()
                .find(|n| n.is_element() && n.tag_name().namespace() == Some(MEDIA_NAMESPACE) && n.tag_name().name() == "thumbnail")
            )
            .and_then(|n| n.attribute("url").map(String::from))
            .or_else(|| child(&item, "enclosure")
                .and_then(|n| n.attribute("url").map(String::from))
            );

        let raw = xml[item.range()].to_string();

        Ok(RSS2Entry {
            guid,
            title,
            link,
            description,
            publication_date,
            image_url,
            raw,
        })
    }
}

fn child<'a, 'input>(parent: &Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    parent.children().find(|n| n.is_element() && n.tag_name().name() == name)
}

fn child_text<'a, 'input>(parent: &Node<'a, 'input>, name: &str) -> Option<String> {
    child(parent, name).map(|n| n.text().unwrap_or("").to_string())
}