use std::{ error::Error, io, time::Duration };

use crossterm::{
    event::{ self, Event, KeyCode, KeyModifiers },
    execute,
    terminal::{ disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen },
};
use ratatui::{
    Frame,
    backend::CrosstermBackend,
    layout::{ Constraint, Direction, Layout },
    style::{ Color, Modifier, Style },
    widgets::{ Block, Borders, Cell, List, ListItem, Paragraph, Row, Table },
    Terminal,
};

use crate::{ config::Config, ipc::fetch_snapshot, stats::{ QueryStatus, StatsSnapshot } };

pub async fn run_tui(config: Config) -> Result<(), Box<dyn Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    loop {
        let snapshot = match fetch_snapshot(config.clone()).await {
            Ok(s) => s,
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(1000)).await;
                continue;
            }
        };

        terminal.draw(|frame| {
            draw(frame, &snapshot);
        })?;

        // non-blocking keypress check
        if event::poll(Duration::ZERO)? {
            if let Event::Key(key) = event::read()? {
                if
                    key.code == KeyCode::Char('q') ||
                    (key.code == KeyCode::Char('c') &&
                        key.modifiers.contains(KeyModifiers::CONTROL))
                {
                    break;
                }
            }
        }

        tokio::time::sleep(Duration::from_millis(1000)).await;
    }

    restore_terminal()?;
    Ok(())
}

fn restore_terminal() -> Result<(), Box<dyn Error>> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

fn draw(frame: &mut Frame, snapshot: &StatsSnapshot) {
    let area = frame.area();

    // split screen into 3 vertical chunks
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0), Constraint::Length(12)])
        .split(area);

    // --- summary bar ---
    let summary = format!(
        "Total: {}  Blocked: {}  Forwarded: {}  Failed: {}  Uptime: {}s  Blocklist: {} domains",
        snapshot.total_queries,
        snapshot.total_blocked,
        snapshot.total_forwarded,
        snapshot.total_failed,
        snapshot.uptime_secs,
        snapshot.blocklist_size
    );
    let summary_widget = Paragraph::new(summary).block(
        Block::default().title(" Tetanus DNS ").borders(Borders::ALL)
    );
    frame.render_widget(summary_widget, chunks[0]);

    // --- recent queries table ---
    let header = Row::new(vec!["Domain", "Type", "Status", "Latency (ms)", "Origin"]).style(
        Style::default().add_modifier(Modifier::BOLD)
    );

    let rows: Vec<Row> = snapshot.recent_queries
        .iter()
        .map(|q| {
            let (status_label, status_style) = match q.status {
                QueryStatus::Forwarded => ("Forwarded", Style::default().fg(Color::Green)),
                QueryStatus::Blocked => ("Blocked", Style::default().fg(Color::Red)),
                QueryStatus::Failed => ("Failed", Style::default().fg(Color::Yellow)),
            };
            Row::new(
                vec![
                    Cell::from(q.domain.clone()),
                    Cell::from(q.query_type.clone()),
                    Cell::from(status_label).style(status_style),
                    Cell::from(q.latency_ms.to_string()),
                    Cell::from(q.origin.clone())
                ]
            )
        })
        .collect();

    let table = Table::new(rows, [
        Constraint::Percentage(30),
        Constraint::Percentage(10),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
        Constraint::Percentage(30),
    ])
        .header(header)
        .block(Block::default().title(" Recent Queries ").borders(Borders::ALL));
    frame.render_widget(table, chunks[1]);

    // --- bottom: top queried + top blocked side by side ---
    let bottom = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[2]);

    let top_queried_items: Vec<ListItem> = snapshot.top_queried
        .iter()
        .take(10)
        .map(|(domain, count)| ListItem::new(format!("{domain}  ({count})")))
        .collect();
    let top_queried_widget = List::new(top_queried_items).block(
        Block::default().title(" Top Queried ").borders(Borders::ALL)
    );
    frame.render_widget(top_queried_widget, bottom[0]);

    let top_blocked_items: Vec<ListItem> = snapshot.top_blocked
        .iter()
        .take(10)
        .map(|(domain, count)| ListItem::new(format!("{domain}  ({count})")))
        .collect();
    let top_blocked_widget = List::new(top_blocked_items).block(
        Block::default().title(" Top Blocked ").borders(Borders::ALL)
    );
    frame.render_widget(top_blocked_widget, bottom[1]);
}
