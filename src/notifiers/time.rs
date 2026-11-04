use std::error::Error;
use std::io::{self, Write};

use chrono::{NaiveDateTime, NaiveTime};
use crossterm::style::Stylize;

use crate::notification_manager::{Notification, Notifier, read_string, write_string};

pub struct TimeNotifier {
    id: String,

    trigger_time: NaiveTime,
    trigger_message: String,

    next_trigger_time: NaiveDateTime
}
impl Notifier for TimeNotifier {
    fn new(id: &str) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        println!("The time must be formated like this: hh:mm.");

        loop {
            print!("Trigger time: ");
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;

            let Ok(trigger_time) = NaiveTime::parse_from_str(input.trim(), "%H:%M") else {
                println!("{}", "Time needs to be in this format: hh:mm".red());
                continue;
            };

            let mut input = String::new();
            loop {
                print!("Text        : ");
                io::stdout().flush()?;

                io::stdin().read_line(&mut input)?;

                if !input.trim().is_empty() {
                    break;
                }
            }

            let trigger_message = input.trim().to_string();
            
            return Ok(Box::new(Self {
                id: id.to_string(),
                
                trigger_time,
                trigger_message,

                next_trigger_time: NaiveDateTime::new(chrono::Local::now().date_naive(), trigger_time)
            }));
        }
    }

    fn new_from_save(notifier_id: &str, reader: &mut dyn std::io::Read) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        let mut reader = reader;

        let trigger_time = NaiveTime::parse_from_str(&read_string(&mut reader)?, "%H:%M")?;
        let trigger_message = read_string(&mut reader)?;

        Ok(Box::new(Self {
            id: notifier_id.to_string(),

            trigger_time,
            trigger_message,

            next_trigger_time: NaiveDateTime::new(chrono::Local::now().date_naive(), trigger_time)
        }))
    }

    fn append_save_info(&self, writer: &mut dyn std::io::Write) -> Result<(), Box<dyn Error>> {
        let mut writer = writer;

        write_string(&mut writer, &self.notifier_type_name())?;
        write_string(&mut writer, &self.notifier_id())?;

        write_string(&mut writer, &self.trigger_time.format("%H:%M").to_string())?;
        write_string(&mut writer, &self.trigger_message)?;

        Ok(())
    }

    fn notifier_type_name(&self) -> String {
        String::from("time")
    }

    fn notifier_id(&self) -> String {
        self.id.clone()
    }

    fn terminal_color(&self) -> colored::Color {
        colored::Color::White
    }

    fn process(&mut self) -> Vec<Notification> {
        let now = chrono::Local::now().naive_local();

        if now >= self.next_trigger_time {
            let notification = Notification {
                message: self.trigger_message.clone(),
                sender_id: self.id.clone(),
                image_source_url: None,
                image_height: None,
                go_to_link: None,
                time: self.next_trigger_time.and_utc(),
            };

            self.next_trigger_time += chrono::Duration::days(1);

            vec![notification]
        } else {
            Vec::new()
        }
    }
}