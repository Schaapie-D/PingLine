use std::path::PathBuf;
use std::process::Command;
use std::error::Error;
use std::{collections::HashMap};
use std::io::{self, BufReader, BufWriter, Read, Write};

use chrono::{DateTime, NaiveDate, Utc};
use colored::{Color, Colorize};
use crossterm::{execute, terminal};

use crate::ascii_art_generator::AsciiArtImage;
use crate::notifiers::{Atom1Notifier, BlueskyNotifier, RSS1Notifier, RSS2Notifier, TimeNotifier, TimerNotifier, TumblrNotifier, TwitterNotifier, YoutubeNotifier};

pub trait Notifier: Send {
    fn new(name: &str) -> Result<Box<dyn Notifier>, Box<dyn Error>>
    where
        Self: Sized;
    fn new_from_save(notifier_id: &str, reader: &mut dyn std::io::Read) -> Result<Box<dyn Notifier>, Box<dyn Error>>
    where 
        Self: Sized;

    fn append_save_info(&self, writer: &mut dyn std::io::Write) -> Result<(), Box<dyn std::error::Error>>;

    fn notifier_type_name(&self) -> String;
    fn notifier_id(&self) -> String;
    fn terminal_color(&self) -> Color;

    fn process(&mut self) -> Vec<Notification>;
}

#[derive(Clone)]
pub struct Notification {
    pub message: String,
    pub sender_id: String,
    pub image_source_url: Option<String>,
    pub image_height: Option<u32>,
    pub go_to_link: Option<String>,
    pub time: DateTime<Utc>
}

pub struct NotificationManager {
    notifiers: HashMap<String, Box<dyn Notifier>>,
    notification_history: Vec<Notification>,

    go_to_link_history: HashMap<String, String>,
    newest_go_to_link: Option<String>,

    newest_date_time: NaiveDate
}
impl NotificationManager {
    pub fn new() -> Self {
        NotificationManager {
            notifiers: HashMap::new(),
            notification_history: Vec::new(),
            go_to_link_history: HashMap::new(),
            newest_go_to_link: None,
            newest_date_time: NaiveDate::MIN
        }
    }

    pub fn load_notification_manager(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let path = save_path();

        if !path.exists() {
            return Ok(());
        }

        let file = std::fs::File::open(path)?;
        let mut reader = BufReader::new(file);

        let notifier_count = read_i32(&mut reader)?;

        for _ in 0..notifier_count {
            let notifier_type = read_string(&mut reader)?;
            let notifier_id = read_string(&mut reader)?;

            let notifier = match notifier_type.as_str() {
                "bluesky" => BlueskyNotifier::new_from_save(&notifier_id, &mut reader)?,
                "tumblr" => TumblrNotifier::new_from_save(&notifier_id, &mut reader)?,
                "youtube" => YoutubeNotifier::new_from_save(&notifier_id, &mut reader)?,
                "twitter" => TwitterNotifier::new_from_save(&notifier_id, &mut reader)?,
                "time" => TimeNotifier::new_from_save(&notifier_id, &mut reader)?,
                "timer" => TimerNotifier::new_from_save(&notifier_id, &mut reader)?,
                "rss2" => RSS2Notifier::new_from_save(&notifier_id, &mut reader)?,
                "rss1" => RSS1Notifier::new_from_save(&notifier_id, &mut reader)?,
                "atom1" => Atom1Notifier::new_from_save(&notifier_id, &mut reader)?,
                _ => {
                    println!("{}", format!("Failed to load notifier {notifier_id}").red());
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("Unknown notifier type: {notifier_type}"),
                    ).into());
                }
            };

            self.notifiers.insert(notifier_id, notifier);
        }

        Ok(())
    }

    pub fn save_config(&self) -> Result<(), Box<dyn std::error::Error>> {
        let path = save_path();

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let file = std::fs::File::create(path)?;
        let mut writer = BufWriter::new(file);

        write_i32(&mut writer, self.notifiers.len() as i32)?;

        for (_notifier_id, notifier) in &self.notifiers {
            notifier.append_save_info(&mut writer)?;
        }

        writer.flush()?;
        Ok(())
    }

    pub fn new_notifier(&mut self, notifier_type: &str, notifier_id: &str) {
        let notifier = match notifier_type {
            "bluesky" => Box::new(BlueskyNotifier::new(notifier_id)),
            "tumblr" => Box::new(TumblrNotifier::new(notifier_id)),
            "youtube" => Box::new(YoutubeNotifier::new(notifier_id)),
            "twitter" => Box::new(TwitterNotifier::new(notifier_id)),
            "time" => Box::new(TimeNotifier::new(notifier_id)),
            "timer" => Box::new(TimerNotifier::new(notifier_id)),
            "rss2" => Box::new(RSS2Notifier::new(notifier_id)),
            "rss1" => Box::new(RSS1Notifier::new(notifier_id)),
            "atom1" => Box::new(Atom1Notifier::new(notifier_id)),
            _ => {
                println!("{}", "Please provide a valid ping type".red());
                return;
            }
        }.unwrap();

        self.notifiers.insert(notifier_id.to_string(), notifier);
        self.process_notifiers();
    }

    pub fn delete_notifier(&mut self, notifier_id: &str) {
        self.notifiers.remove(notifier_id);
    }

    pub fn list_notifiers(&self) -> Vec<(String, String)> {
        let mut notifiers = Vec::new();

        for (id, notifier) in &self.notifiers {
            notifiers.push((notifier.notifier_type_name(), id.clone()));
        }

        return notifiers;
    }

    pub fn process_notifiers(&mut self) {
        let mut notifications = Vec::new();

        for notifier in &mut self.notifiers {
            for notification in notifier.1.process() {
                notifications.push(notification);
            }
        }

        notifications.sort_by(|a, b| a.time.cmp(&b.time));

        for notification in notifications {
            self.process_notification(&notification, true);
        }
    }

    fn process_notification(&mut self, notification: &Notification, add_to_history: bool) {
        if self.newest_date_time != notification.time.date_naive() {
            println!("{}", format!("================= {} =================", notification.time.format("%d/%m/%Y")).white());
            self.newest_date_time = notification.time.date_naive();
        }

        let Some(notifier) = self.notifiers.get(&notification.sender_id) else {
            return;
        };

        let text = format!("{} | {} - {}", notification.time.format("%H:%M"), notifier.notifier_type_name(), notification.message);

        if add_to_history {
            self.notification_history.push(notification.clone());
        }

        if let Some(go_to_link) = notification.go_to_link.as_ref() {
            self.newest_go_to_link = Some(go_to_link.clone());
            self.go_to_link_history.insert(notifier.notifier_id(), go_to_link.clone());
        }

        println!("{}", text.color(notifier.terminal_color()));

        if let Some(image_source_url) = notification.image_source_url.as_ref() && let Some(image_height) = notification.image_height {
            if let Ok(ascii_art) = super::ascii_art_generator::get_ascii_art_from_url(image_source_url, image_height) {
                write_image(&ascii_art, notifier.terminal_color());
            }
        }
    }

    pub fn rewrite_notification_lines(&mut self) {
        execute!(io::stdout(), terminal::Clear(terminal::ClearType::All))
            .expect("Failed to read user input");

        self.newest_date_time = NaiveDate::MIN;
        self.notification_history.sort_by(|a, b| a.time.cmp(&b.time));

        for i in 0..self.notification_history.len() {
            let notification = self.notification_history[i].clone();
            self.process_notification(&notification, false);
        }
    }

    pub fn go_to_notification_link(&self, notifier_id: Option<&str>) {
        let link = notifier_id
            .and_then(|id| self.go_to_link_history.get(id))
            .or(self.newest_go_to_link.as_ref());

        let Some(link) = link else {
            return;
        };

        #[cfg(target_os = "windows")]
        {
            let _ = Command::new("cmd")
                .args(["/C", "start", "", link])
                .spawn();
        }

        #[cfg(target_os = "macos")]
        {
            let _ = Command::new("open")
                .arg(link)
                .spawn();
        }

        #[cfg(target_os = "linux")]
        {
            let _ = Command::new("xdg-open")
                .arg(link)
                .spawn();
        }
    }
}

fn write_image(ascii_art_image: &AsciiArtImage, text_color: Color) {
    print!("\x1b[?7l");

    for line in &ascii_art_image.frame_rows {
        print!("{}", "      | ".color(text_color));
        println!("{}", line);
    }

    print!("\x1b[?7h");
}

fn save_path() -> PathBuf {
    dirs::config_dir()
        .expect("Could not find config directory")
        .join("PingLine")
        .join("pingline.cfg.new")
}

pub fn write_i32(writer: &mut impl Write, value: i32) -> Result<(), Box<dyn std::error::Error>> {
    Ok(writer.write_all(&value.to_le_bytes())?)
}

pub fn read_i32(reader: &mut impl Read) -> Result<i32, Box<dyn std::error::Error>> {
    let mut bytes = [0u8; 4];
    reader.read_exact(&mut bytes)?;
    Ok(i32::from_le_bytes(bytes))
}

pub fn write_string(writer: &mut impl Write, value: &str) -> Result<(), Box<dyn std::error::Error>> {
    write_i32(writer, value.len() as i32)?;
    Ok(writer.write_all(value.as_bytes())?)
}

pub fn read_string(reader: &mut impl Read) -> Result<String, Box<dyn std::error::Error>> {
    let length = read_i32(reader)? as usize;
    let mut bytes = vec![0u8; length];
    reader.read_exact(&mut bytes)?;

    Ok(String::from_utf8(bytes)?)
}