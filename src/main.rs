mod cli;
mod matching;
mod process;
mod util;
mod win32;

use std::collections::HashMap;

use clap::Parser;
use colored::Colorize;
use winapi::shared::minwindef::DWORD;
use winapi::um::synchapi::Sleep;
use wmi::{
    WMIConnection,
    WMIResult,
};

use cli::{
    TAG_WIDTH,
    debug_tag,
    format_command_line,
    prompt_yn,
};
use matching::{
    matches_any,
    parse_patterns,
};
use process::ProcessTracker;
use util::{
    beep,
    timestamp,
};
use win32::{
    get_command_line,
    resume_process,
    suspend_process,
};

use crate::process::ProcessInfo;

#[derive(Parser)]
#[command(name = "spygirl", about = "Watch for new processes and suspend them")]
struct Cli {
    /// Child process name(s) to watch for (case-insensitive, supports * wildcard).
    /// Multiple patterns can be separated by `;` (e.g. "python.exe;ruby.exe;node*")
    child: String,

    /// Parent process filter: a PID number or a process name (supports * wildcard)
    #[arg(long)]
    parent: Option<String>,

    /// Suppress debug output of processes being spawned by targets
    #[arg(long)]
    clean: bool,

    /// Polling interval in milliseconds
    #[arg(long, default_value_t = 50)]
    interval: u32,

    /// Exclude filter for debug output. Processes matching these patterns are hidden
    /// from debug lines.
    ///
    /// Semicolon-delimited patterns (e.g. "conhost*;csrss*") or a path to a newline-delimited file of patterns.
    #[arg(long)]
    filter: Option<String>,
}

fn main() {
    let cli = Cli::parse();

    let child_patterns = parse_patterns(&cli.child);
    let filter_patterns = cli.filter.as_deref().map(parse_patterns);

    let parent_filter = cli.parent.map(|p| {
        if let Ok(pid) = p.parse::<u32>() {
            ParentFilter::ByPid(pid)
        } else {
            ParentFilter::ByName(p)
        }
    });

    // Try to create a [`WMIConnection`].
    let wmi_conn = WMIConnection::new();
    if let Err(ref e) = wmi_conn {
        eprintln!(
            "{} Failed to init WMI: {e} — command lines won't be shown",
            "[WARN]".yellow().bold(),
        );
    }

    // Print tracking config.
    match &parent_filter {
        Some(ParentFilter::ByPid(pid)) => {
            println!(
                "Watching for \"{}\" with parent PID {}",
                cli.child.cyan(),
                pid.to_string().yellow()
            );
        }
        Some(ParentFilter::ByName(name)) => {
            println!(
                "Watching for \"{}\" with parent process \"{}\"",
                cli.child.cyan(),
                name.green()
            );
        }
        None => {
            println!("Watching for \"{}\" (any parent)", cli.child.cyan());
        }
    }
    if let Some(ref filter) = filter_patterns {
        println!("Excluding from debug: {}", filter.join("; ").dimmed());
    }
    println!("{}\n", "Press Ctrl+C to exit.".white().underline().bold());

    // Tracker will be instantiated filtering out all presently existing processes.
    let mut tracker = ProcessTracker::new();

    // Keeps track of how many processes of the same name have been started now.
    let mut spawn_counts: HashMap<String, usize> = HashMap::new();

    loop {
        // Polling interval.
        //
        // In some scenarios, you may need a lower one (eg. debuggers), or might do
        // just fine with a higher one.
        //
        // Ideally, this would instead be implemented  using ETW (or a driver).
        unsafe { Sleep(cli.interval) };

        // Check for the processes created since last update.
        let new_processes = tracker.update();

        // Debug: print newly spawned processes
        if !cli.clean {
            for process in &new_processes {
                if let Some(ref filter) = parent_filter
                    && !filter.matches(process)
                {
                    continue;
                }

                if let Some(ref fp) = filter_patterns
                    && matches_any(&process.name, fp)
                {
                    continue;
                }

                let count = spawn_counts.entry(process.parent_name.clone()).or_default();
                *count += 1;
                eprintln!(
                    "{} {} {} #{} {}",
                    timestamp().dimmed(),
                    debug_tag(&process.parent_name),
                    process.name.as_str().white().bold(),
                    count.to_string().white().bold(),
                    format!("(PID {})", process.pid).dimmed(),
                );
            }
        }

        // Look for new matching child processes
        for process in &new_processes {
            if !matches_any(&process.name, &child_patterns) {
                continue;
            }
            if let Some(ref filter) = parent_filter
                && !filter.matches(process)
            {
                continue;
            }

            // Try to suspend the process, which will increase the suspend count
            // for every (present) thread by 1.
            //
            // If the handle has gone invalid, or never had the right permissions
            // to begin with, this will fail.
            if suspend_process(process.pid) {
                notify_suspended_process(&wmi_conn, process);
            } else {
                println!(
                    "Found \"{}\" (PID {}) but failed to suspend it.",
                    process.name, process.pid
                );
                continue;
            }

            if prompt_yn("Resume this process? [y/n]:") {
                // Try to resume the process, which will decrease the suspend count
                // for every (present) thread by 1.
                //
                // Ditto.
                if resume_process(process.pid) {
                    println!("{}\n", format!("Resumed PID {}.", process.pid).green());
                } else {
                    println!(
                        "{}\n",
                        format!("Failed to resume PID {}.", process.pid).red()
                    );
                }
            } else {
                println!(
                    "{}\n",
                    format!("Left PID {} suspended.", process.pid).yellow()
                );
            }

            println!("Resuming scan...");
            break;
        }
    }
}

/// A process has been suspended. Print out the information, and beep to
/// inform the user.
fn notify_suspended_process(wmi_conn: &WMIResult<WMIConnection>, process: &ProcessInfo) {
    // Announce the user. Might be missed easily for headless applications,
    // or non-trivially predictable process creation.
    beep();

    println!(
        "{} {} {} {}",
        timestamp().dimmed(),
        format!("[{:<TAG_WIDTH$}]", "*** SUSPENDED").red().bold(),
        process.name.red().bold(),
        format!(
            "(PID {}, parent {}:{})",
            process.pid, process.parent_name, process.parent_pid
        )
        .dimmed(),
    );

    print_command_line(wmi_conn, process.pid);
}

/// Pretty-print the command line for a process.
///
/// # Arguments
///
/// * `wmi_conn`: should contain a [`WMIConnection`] that will be used to query
///   the command line in a portable way.
/// * `pid`: The process for which the query will be made.
fn print_command_line(wmi_conn: &WMIResult<WMIConnection>, pid: DWORD) {
    if let Ok(wmi) = wmi_conn {
        let indent = " ".repeat(TAG_WIDTH + 15);
        match get_command_line(wmi, pid) {
            Some(command_line) => {
                println!(
                    "{}{} {}",
                    indent,
                    "╰─".dimmed(),
                    format_command_line(&command_line),
                );
            }
            None => {
                println!(
                    "{}{} {}",
                    indent,
                    "╰─".dimmed(),
                    "(command line unavailable)".dimmed(),
                );
            }
        }
    }
}

#[derive(Debug)]
enum ParentFilter {
    ByPid(DWORD),
    ByName(String),
}

impl ParentFilter {
    fn matches(&self, proc: &ProcessInfo) -> bool {
        match self {
            Self::ByPid(pid) => proc.parent_pid == *pid,
            Self::ByName(name) => matching::glob_match(&proc.parent_name, name, false),
        }
    }
}
