use std::error::Error;

use chrono::{DateTime, Utc};
use reqwest::blocking::Client;
use roxmltree::{Document, Node};

const MEDIA_NAMESPACE: &str = "http://search.yahoo.com/mrss/";

pub struct Atom1Entry {
    pub id: String,
    pub title: String,
    pub link: Option<String>,
    pub content: Option<String>,
    pub author_name: Option<String>,
    pub published: DateTime<Utc>,
    pub image_url: Option<String>,

    pub raw: String
}

pub struct Atom1Parser {
    pub url: String,

    pub feed_title: Option<String>,
    pub feed_subtitle: Option<String>,
    pub feed_link: Option<String>,
    pub author_name: Option<String>,
    pub author_url: Option<String>,
    pub feed_icon_url: Option<String>,
    pub feed_logo_url: Option<String>,

    client: Client
}
impl Atom1Parser {
    pub fn new(url: &str) -> Result<Self, reqwest::Error> {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .user_agent("PingLine/1.0.0 (+https://github.com/Schaapie-D2/PingLine)")
            .build()?;

        Ok(Self {
            url: url.to_string(),

            feed_title: None,
            feed_subtitle: None,
            feed_link: None,
            author_name: None,
            author_url: None,
            feed_icon_url: None,
            feed_logo_url: None,

            client
        })
    }

    pub fn get_and_parse_feed(&mut self) -> Result<Vec<Atom1Entry>, Box<dyn Error>> {
        let response = self.client.get(&self.url)
            .header("Accept", "application/atom+xml, application/rss+xml, application/xml, text/xml;q=0.9, */*;q=0.8")
            .send()?
            .error_for_status()?;

        let xml = response.text()?;
        self.parse_feed(&xml)
    }

    pub fn parse_feed(&mut self, feed_xml: &str) -> Result<Vec<Atom1Entry>, Box<dyn Error>> {
        let document = Document::parse(feed_xml)?;
        let root = document.root_element();

        self.feed_title = Some(
            child_text(&root, "title")
                .expect("Channel does not have a title")
        );
        self.feed_subtitle = child_text(&root, "subtitle");

        self.feed_link = root.children()
            .find(|n| n.is_element() && n.attribute("rel") == Some("alternate"))
            .and_then(|n| n.attribute("href").map(String::from));
        
        self.feed_icon_url = child_text(&root, "icon");
        self.feed_logo_url = child_text(&root, "logo");

        if let Some(author) = child(&root, "author") {
            self.author_name = child_text(&author, "name");
            self.author_url = child_text(&author, "uri");
        }

        let mut entries = Vec::new();

        for entry in root.children().filter(|node| {
            node.is_element() && node.tag_name().name() == "entry"
        }) {
            entries.push(self.parse_entry(entry, feed_xml)?);
        }

        entries.sort_by(|a, b| b.published.cmp(&a.published));

        Ok(entries)
    }

    fn parse_entry(&self, entry: Node, xml: &str) -> Result<Atom1Entry, Box<dyn Error>> {
        let id = child_text(&entry, "id")
            .ok_or("Entry missing id")?;

        let title = child_text(&entry, "title")
            .ok_or("Entry missing title")?;

        let link = child_text(&entry, "link");

        let content = child_text(&entry, "summary")
            .or_else(|| {
                child(&entry, "content").map(|element| {
                    let content_type = element.attribute("type").unwrap_or("text");

                    if content_type == "xhtml" {
                        element
                            .children()
                            .find(|node| node.is_element())
                            .map(|node| node.text().unwrap_or("").to_string())
                            .unwrap_or_default()
                    } else {
                        element.text().unwrap_or("").to_string()
                    }
                })
            });
        
        let author_name = child(&entry, "author")
            .and_then(|n| child_text(&n, "name"))
            .or_else(|| self.author_name.clone());

        let published = child_text(&entry, "published")
            .or_else(|| child_text(&entry, "updated"))
            .and_then(|date| DateTime::parse_from_rfc3339(&date).ok().map(|dt| dt.with_timezone(&Utc)))
            .ok_or("Entry missing published/updated")?;

        let image_url = entry.children()
            .find(|n| n.is_element() && n.tag_name().name() == "link" && n.attribute("rel") == Some("enclosure") && n.attribute("type").unwrap_or("").starts_with("image/"))
            .and_then(|n| n.attribute("href").map(String::from))
            .or_else(|| entry.children()
                .find(|n| n.is_element() && n.tag_name().namespace() == Some(MEDIA_NAMESPACE) && n.tag_name().name() == "thumbnail")
                .and_then(|n| n.attribute("url").map(String::from))
            );

        let raw = xml[entry.range()].to_string();

        Ok(Atom1Entry {
            id,
            title,
            link,
            content,
            author_name,
            published,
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