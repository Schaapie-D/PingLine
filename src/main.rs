use std::{io, mem, sync::{Arc, Mutex}, thread};
use colored::Colorize;
use crossterm::{execute, terminal};
use notification_manager::NotificationManager;

mod notification_manager;
mod ascii_art_generator;
mod notifiers;
mod parsers;

macro_rules! check_arg_count {
    ($needed_args:expr, $arg_count:expr) => {
        if $arg_count != $needed_args {
            println!("{}", format!("This command needs {} arguments", $needed_args).red());
            return;
        }
    };
}

struct AppContext {
    pub notification_manager: Arc<Mutex<NotificationManager>>,
    pub is_running: bool
}

fn main() {
    execute!(io::stdout(), terminal::SetTitle("PingLine"))
        .expect("Failed to set terminal title");

    print!("{}", "Hello! Welcome to ".white());
    print!("{}", "PingLine".cyan());
    println!("{}", "!\nUse the help command to start configurating!\n".white());

    let notification_manager = Arc::new(Mutex::new(NotificationManager::new()));

    if let Err(error) = notification_manager.lock().unwrap().load_notification_manager() {
        println!("{}", format!("Failed to load config: {error}").red());
    }

    let mut app_context = AppContext {
        notification_manager: notification_manager.clone(),
        is_running: true
    };

    let processing_manager = notification_manager.clone();
    thread::spawn(move || {
        loop {
            {
                let mut manager = processing_manager.lock().unwrap();
                manager.process_notifiers();
            }

            thread::sleep(std::time::Duration::from_secs(60));
        }
    });

    while app_context.is_running == true {
        let mut input = String::new();
        io::stdin().read_line(&mut input)
            .expect("Failed to read user input");

        execute_command(&input, &mut app_context);
    }
}

fn execute_command(input: &str, app_context: &mut AppContext) {
    let args = parse_command_args(input);
    let command = args.0.to_lowercase();
    let args = args.1;
    let mut skip_rewrite = false;

    let mut notification_manager = app_context.notification_manager.lock().unwrap();

    match command.as_str() {
        "help" => {
            print_help();
            skip_rewrite = true;
        }
        "clear" => {
            execute!(io::stdout(), terminal::Clear(terminal::ClearType::All))
                .expect("Failed to clear terminal");
            skip_rewrite = true;
        }
        "rewrite" => {
            // already done
        }
        "save" => {
            if let Err(error) = notification_manager.save_config() {
                println!("{}", format!("Failed to save config: {error}").red());
            }
        }
        "exit" => {
            app_context.is_running = false;
            skip_rewrite = true;
        }

        "newnotifier" => {
            check_arg_count!(2, args.len());
            notification_manager.new_notifier(&args[0].to_lowercase(), &args[1]);
        }
        "delnotifier" => {
            check_arg_count!(1, args.len());
            notification_manager.delete_notifier(&args[0]);
        }
        "lsnotifiers" => {
            let notifiers = notification_manager.list_notifiers();

            for notifier in &notifiers {
                println!("{}:{}", &notifier.0, &notifier.1);
            }
            skip_rewrite = true;
        }
        "lsnotifiertypes" => {
            print_notifier_types();
            skip_rewrite = true;
        }
        "go" => {
            if args.len() == 1 {
                notification_manager.go_to_notification_link(Option::Some(&args[0]));
            } else {
                notification_manager.go_to_notification_link(Option::None);
            }
        }

        _ => {
            println!("{}", "Command not found".red());
            skip_rewrite = true;
        }
    }

    if !skip_rewrite {
        notification_manager.rewrite_notification_lines();
    }
}

fn parse_command_args(input: &str) -> (String, Vec<String>) {
    let mut args = Vec::new();
    let mut current_arg = String::new();
    let mut in_quotes = false;

    for char in input.chars() {
        if char == '"' {
            in_quotes = !in_quotes;
        }
        else if char.is_whitespace() && !in_quotes {
            if !current_arg.is_empty() {
                args.push(mem::take(&mut current_arg));
            }
        }
        else {
            current_arg.push(char);
        }
    }

    if !current_arg.is_empty() {
        args.push(current_arg);
    }

    if args.is_empty() {
        return (String::new(), Vec::new());
    }

    let command = args.remove(0);
    (command, args)
}

fn print_help() {
    println!("Notation: <required> | [optional]");
    println!();
    println!("GENERAL COMMANDS");
    println!("help                           - Show this help menu");
    println!("clear                          - Clear the console");
    println!("rewrite                        - Clear screen and redraw all notification lines");
    println!("save                           - Save the configuration");
    println!("exit                           - Close the application");
    println!();
    println!("NOTIFIER MANAGEMENT");
    println!("newnotifier <type> <id>        - Create a new notifier");
    println!("  Example: newnotifier youtube NewYoutubeNotifier");
    println!("           newnotifier time NewTimeNotifier");
    println!();
    println!("delnotifier <id>               - Delete a notifier");
    println!("  Example: delnotifier UC123456");
    println!();
    println!("lsnotifiers                    - List all notifier IDs");
    println!("lsnotifiertype                 - List all notifier types");
    println!("go [id]                        - Open the notifier link");
    println!("  Example: go UC123456");
    println!("           go");
    println!();
    print_notifier_types();
}

fn print_notifier_types() {
    println!("Available Notifier Types:");
    println!("- Youtube  (youtube)");
    println!("- Twitter  (twitter)");
    println!("- Bluesky  (bluesky)");
    println!("- Tumblr   (tumblr)");
    println!("- RSS 1.0  (rss1)");
    println!("- RSS 2.0  (rss2)");
    println!("- Atom 1.0 (atom1)");
    println!("- Time     (time)");
    println!("- Timer    (timer)");
}