use std::error::Error;
use std::io::{self, Write};

use chrono::{Duration, NaiveDateTime};
use colored::Colorize;

use crate::notification_manager::{Notification, Notifier, read_i32, read_string, write_i32, write_string};

pub struct TimerNotifier {
    id: String,

    trigger_time: Duration,
    trigger_message: String,

    next_trigger_time: NaiveDateTime
}
impl Notifier for TimerNotifier {
    fn new(id: &str) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        println!("The time must be formated like this: hh:mm.");

        loop {
            print!("Trigger time: ");
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;

            let Some((hours, minutes)) = input.trim().split_once(':') else {
                println!("{}", "Time needs to be in this format: hh:mm".red());
                continue;
            };

            let Ok(hours) = hours.parse::<i64>() else {
                println!("{}", "Time needs to be in this format: hh:mm".red());
                continue;
            };
            let Ok(minutes) = minutes.parse::<i64>() else {
                println!("{}", "Time needs to be in this format: hh:mm".red());
                continue;
            };

            if hours < 0 || !(0..60).contains(&minutes) || (hours == 0 && minutes == 0) {
                println!("{}", "Time needs to be in this format: hh:mm".red());
                continue;
            }

            let trigger_time = chrono::Duration::hours(hours) + chrono::Duration::minutes(minutes);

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

                next_trigger_time: chrono::Local::now().naive_local() + trigger_time
            }));
        }
    }

    fn new_from_save(notifier_id: &str, reader: &mut dyn std::io::Read) -> Result<Box<dyn Notifier>, Box<dyn Error>> {
        let mut reader = reader;

        let trigger_time = chrono::Duration::nanoseconds(read_i32(&mut reader)? as i64);
        let trigger_message = read_string(&mut reader)?;

        Ok(Box::new(Self {
            id: notifier_id.to_string(),

            trigger_time,
            trigger_message,

            next_trigger_time: chrono::Local::now().naive_local() + trigger_time
        }))
    }

    fn append_save_info(&self, writer: &mut dyn std::io::Write) -> Result<(), Box<dyn Error>> {
        let mut writer = writer;

        write_string(&mut writer, &self.notifier_type_name())?;
        write_string(&mut writer, &self.notifier_id())?;

        write_i32(&mut writer, self.trigger_time.num_minutes() as i32)?;
        write_string(&mut writer, &self.trigger_message)?;

        Ok(())
    }

    fn notifier_type_name(&self) -> String {
        String::from("timer")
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

            self.next_trigger_time = chrono::Local::now().naive_local() + self.trigger_time;

            vec![notification]
        } else {
            Vec::new()
        }
    }
}