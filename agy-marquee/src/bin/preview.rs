use crossterm::{
    cursor::{Hide, MoveTo},
    execute, queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal::{enable_raw_mode, disable_raw_mode, Clear, ClearType},
    event::{poll, read, Event, KeyCode},
};
use std::io::{stdout, Write};
use std::time::Duration;
use unicode_width::UnicodeWidthChar;

fn display_width(s: &str) -> usize {
    s.chars().map(|c| c.width().unwrap_or(0)).sum()
}

fn slice_display_width(s: &str, start_width: isize, max_width: usize) -> String {
    if start_width >= display_width(s) as isize {
        return " ".repeat(max_width);
    }

    let mut current_width = 0isize;
    let mut result = String::new();
    let mut added_width = 0;

    for c in s.chars() {
        let cw = c.width().unwrap_or(0) as isize;
        if current_width >= start_width {
            if added_width + cw as usize > max_width {
                break;
            }
            if current_width < start_width {
                // Should not happen with the conditions above
            } else {
                result.push(c);
                added_width += cw as usize;
            }
        } else if current_width + cw > start_width {
            result.push(' ');
            added_width += 1;
        }
        current_width += cw;
    }
    
    while added_width < max_width {
        result.push(' ');
        added_width += 1;
    }
    result
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut stdout = stdout();
    enable_raw_mode()?;
    execute!(stdout, Hide, Clear(ClearType::All))?;

    let text = "터미널 UI 렌더링 테스트 ❯ 10가지 다양한 스타일 ❯ 마음에 드는 번호를 선택해주세요";
    let text_len = display_width(text);
    
    let mut tick: usize = 0;
    
    loop {
        // Handle exit
        if poll(Duration::from_millis(0))? {
            if let Event::Key(event) = read()? {
                if event.code == KeyCode::Char('q') || event.code == KeyCode::Esc || event.code == KeyCode::Char('c') {
                    break;
                }
            }
        }

        let (width, _) = crossterm::terminal::size().unwrap_or((80, 20));
        let w = width as usize - 25; // Reserve 25 chars for label
        
        let repeated = format!("{}    |    {}    |    {}", text, text, text);
        
        for i in 1..=10 {
            queue!(stdout, MoveTo(0, i as u16), SetBackgroundColor(Color::Reset), SetForegroundColor(Color::White))?;
            
            let label = match i {
                1 => " 1. Smooth Scroll (Left):",
                2 => " 2. Smooth Scroll (Right):",
                3 => " 3. Ping-Pong Bounce:",
                4 => " 4. Typewriter:",
                5 => " 5. Word Ticker (Jump):",
                6 => " 6. Static Left-Truncate:",
                7 => " 7. Static Right-Truncate:",
                8 => " 8. Powerline Ribbon:",
                9 => " 9. Slide In / Out:",
                10 => "10. Color Pulse (RGB):",
                _ => "",
            };
            
            queue!(stdout, Print(format!("{:<25}", label)), SetBackgroundColor(Color::AnsiValue(24)), SetForegroundColor(Color::AnsiValue(250)))?;
            
            let mut display = String::new();
            
            match i {
                1 => {
                    // 1. Smooth Left
                    let offset = (tick / 2) % (text_len + 9);
                    display = slice_display_width(&repeated, offset as isize, w);
                }
                2 => {
                    // 2. Smooth Right
                    let cycle = text_len + 9;
                    let offset = cycle - ((tick / 2) % cycle);
                    display = slice_display_width(&repeated, offset as isize, w);
                }
                3 => {
                    // 3. Ping Pong
                    if text_len > w {
                        let diff = text_len - w;
                        let cycle = diff * 2;
                        let pos = (tick / 2) % cycle;
                        let offset = if pos < diff { pos } else { cycle - pos };
                        display = slice_display_width(text, offset as isize, w);
                    } else {
                        display = slice_display_width(text, 0, w);
                    }
                }
                4 => {
                    // 4. Typewriter
                    let cycle = text_len + 20; // pause at end
                    let pos = (tick / 2) % cycle;
                    if pos < text_len {
                        display = slice_display_width(text, 0, pos);
                        display = format!("{:<width$}", display, width=w);
                    } else {
                        display = slice_display_width(text, 0, w);
                    }
                }
                5 => {
                    // 5. Word Ticker
                    let words: Vec<&str> = text.split_whitespace().collect();
                    let word_idx = (tick / 15) % words.len();
                    let current_words = words[word_idx..].join(" ");
                    display = slice_display_width(&current_words, 0, w);
                }
                6 => {
                    // 6. Left Truncate
                    if text_len > w {
                        let offset = text_len - w + 3;
                        display = format!("...{}", slice_display_width(text, offset as isize, w - 3));
                    } else {
                        display = slice_display_width(text, 0, w);
                    }
                }
                7 => {
                    // 7. Right Truncate
                    if text_len > w {
                        display = format!("{}...", slice_display_width(text, 0, w - 3));
                    } else {
                        display = slice_display_width(text, 0, w);
                    }
                }
                8 => {
                    // 8. Powerline
                    let bg = Color::AnsiValue(24); // Blue
                    let fg = Color::AnsiValue(250);
                    let powerline_text = slice_display_width(text, 0, w - 2);
                    
                    queue!(
                        stdout,
                        SetBackgroundColor(bg),
                        SetForegroundColor(fg),
                        Print(powerline_text),
                        SetBackgroundColor(Color::Reset),
                        SetForegroundColor(bg),
                        Print(" "),
                        SetForegroundColor(Color::Reset)
                    )?;
                    continue; // skip default print
                }
                9 => {
                    // 9. Slide In / Out
                    let cycle = text_len + w + 20;
                    let mut pos = ((tick / 2) as isize) % (cycle as isize);
                    let offset = pos - (w as isize);
                    if offset < 0 {
                        let spaces = (-offset) as usize;
                        display = " ".repeat(spaces) + &slice_display_width(text, 0, w - spaces);
                    } else {
                        display = slice_display_width(text, offset, w);
                    }
                }
                10 => {
                    // 10. Color Pulse
                    let colors = [39, 45, 51, 87, 123, 159, 195, 231];
                    let color_idx = (tick / 4) % colors.len();
                    queue!(
                        stdout,
                        SetBackgroundColor(Color::AnsiValue(24)),
                        SetForegroundColor(Color::AnsiValue(colors[color_idx])),
                        Print(slice_display_width(text, 0, w))
                    )?;
                    continue; // skip default print
                }
                _ => {}
            }
            
            queue!(stdout, Print(display))?;
        }
        
        queue!(
            stdout, 
            MoveTo(0, 12), 
            SetBackgroundColor(Color::Reset), 
            SetForegroundColor(Color::Yellow),
            Print(" (Press 'q' or 'ESC' to exit preview) ")
        )?;
        
        stdout.flush()?;
        std::thread::sleep(Duration::from_millis(30));
        tick += 1;
    }

    disable_raw_mode()?;
    execute!(stdout, Clear(ClearType::All), MoveTo(0, 0))?;
    Ok(())
}
