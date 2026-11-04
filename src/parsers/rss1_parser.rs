use std::error::Error;

use reqwest::blocking::Client;
use roxmltree::{Document, Node};

const RDF_NAMESPACE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const RSS_NAMESPACE: &str = "http://purl.org/rss/1.0/";

pub struct RSS1Entry {
    pub id: String,
    pub title: String,
    pub link: String,
    pub description: Option<String>,

    pub raw: String
}

pub struct RSS1Parser {
    pub url: String,

    pub channel_title: Option<String>,
    pub channel_link: Option<String>,
    pub channel_description: Option<String>,
    pub channel_image_url: Option<String>,

    client: Client
}
impl RSS1Parser {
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

    pub fn get_and_parse_feed(&mut self) -> Result<Vec<RSS1Entry>, Box<dyn Error>> {
        let response = self.client.get(&self.url)
            .header("Accept", "application/rss+xml, application/xml")
            .send()?
            .error_for_status()?;

        let xml = response.text()?;
        self.parse_feed(&xml)
    }

    pub fn parse_feed(&mut self, feed_xml: &str) -> Result<Vec<RSS1Entry>, Box<dyn Error>> {
        let document = Document::parse(feed_xml)?;
        let root = document.root_element();

        let channel = child(&root, RSS_NAMESPACE, "channel")
            .expect("Invalid RSS 1.0 xml structure. Missing channel.");

        self.channel_title = Some(
            child_text(&channel, RSS_NAMESPACE, "title")
                .expect("Channel does not have a title")
        );
        self.channel_link = Some(
            child_text(&channel, RSS_NAMESPACE, "link")
                .expect("Channel does not have a link")
        );
        self.channel_description = Some(
            child_text(&channel, RSS_NAMESPACE, "description")
                .expect("Channel does not have a description")
        );

        self.channel_image_url = child(&channel, RSS_NAMESPACE, "image")
            .and_then(|image| image.attribute((RDF_NAMESPACE, "resource")).and_then(|s| Some(s.to_string())));

        let sequence = child(&channel, RSS_NAMESPACE, "items")
            .and_then(|items| child(&items, RDF_NAMESPACE, "Seq"));

        let mut entries = Vec::new();

        if let Some(sequence) = sequence {
            for reference in sequence.children()
                .filter(|n| n.is_element() && n.tag_name().namespace() == Some(RDF_NAMESPACE) && n.tag_name().name() == "li") {
                    let Some(resource) = reference.attribute((RDF_NAMESPACE, "resource")) else {
                        continue;
                    };

                    let Some(item) = root.children().find(|n| {
                        n.is_element()
                            && n.tag_name().namespace() == Some(RSS_NAMESPACE)
                            && n.tag_name().name() == "item"
                            && n.attribute((RDF_NAMESPACE, "about")) == Some(resource)
                    }) else {
                        continue;
                    };

                    entries.push(self.parse_item(item, feed_xml)?);
                }
        } else {
            for item in root.children()
                .filter(|n| n.is_element() && n.tag_name().namespace() == Some(RSS_NAMESPACE) && n.tag_name().name() == "item") {
                    entries.push(self.parse_item(item, feed_xml)?);
                }
        }

        Ok(entries)
    }

    fn parse_item(&self, item: Node, xml: &str) -> Result<RSS1Entry, Box<dyn Error>> {
        let link = child_text(&item, RSS_NAMESPACE, "link")
            .ok_or("Entry missing link")?;

        let id = item.attribute((RDF_NAMESPACE, "about"))
            .map(str::to_string)
            .or(Some(link.clone()))
            .ok_or("RSS item missing rdf:about and link")?;

        let title = child_text(&item, RSS_NAMESPACE, "title")
            .ok_or("Entry missing title")?;

        let description = child_text(&item, RSS_NAMESPACE, "description");

        let raw = xml[item.range()].to_string();

        Ok(RSS1Entry {
            id,
            title,
            link,
            description,
            raw,
        })
    }
}

fn child<'a, 'input>(parent: &Node<'a, 'input>, namespace: &str, name: &str) -> Option<Node<'a, 'input>> {
    parent.children().find(|n| 
        n.is_element() && n.tag_name().namespace() == Some(namespace) && n.tag_name().name() == name
    )
}

fn child_text<'a, 'input>(parent: &Node<'a, 'input>, namespace: &str, name: &str) -> Option<String> {
    child(parent, namespace, name)
        .map(|n| n.text().unwrap_or("").trim().to_string())
}