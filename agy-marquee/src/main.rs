use crossterm::{
    cursor::{Hide, MoveTo},
    execute, queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal::{enable_raw_mode, Clear, ClearType},
};
use serde::Deserialize;
use std::env;
use std::fs;
use std::io::{stdout, Write};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};
use unicode_width::UnicodeWidthChar;

#[derive(Deserialize, Default)]
struct State {
    #[serde(rename = "bgColour")]
    bg_colour: Option<String>,
    #[serde(rename = "fgColour")]
    fg_colour: Option<String>,
    #[serde(rename = "flowText")]
    flow_text: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
struct StyledChar {
    c: char,
    fg: Color,
    bg: Color,
}

fn parse_hex(hex: &str) -> (u8, u8, u8) {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        (r, g, b)
    } else {
        (50, 50, 50)
    }
}

fn is_light_color(r: u8, g: u8, b: u8) -> bool {
    let luminance = 0.299 * (r as f32) + 0.587 * (g as f32) + 0.114 * (b as f32);
    luminance > 140.0
}

fn display_width_styled(styled: &[StyledChar]) -> usize {
    styled.iter().map(|sc| sc.c.width().unwrap_or(0)).sum()
}

fn build_styled_string(flow_text: &str, base_bg_hex: &str, text_fg_hex: &str) -> (Vec<StyledChar>, Vec<usize>) {
    let segments: Vec<&str> = flow_text.split('❯').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let mut result = Vec::new();
    let mut node_widths = Vec::new();

    let (br, bg_col, bb) = parse_hex(base_bg_hex);
    let (fr, fg_col, fb) = parse_hex(text_fg_hex);
    let default_text_fg = Color::Rgb { r: fr, g: fg_col, b: fb };

    for (i, seg) in segments.iter().enumerate() {
        let mut node_styled = Vec::new();
        
        let step = (i as f32) * 0.12;
        let step = if step > 0.8 { 0.8 } else { step };
        
        let r = br.saturating_add(((255.0 - br as f32) * step) as u8);
        let g = bg_col.saturating_add(((255.0 - bg_col as f32) * step) as u8);
        let b = bb.saturating_add(((255.0 - bb as f32) * step) as u8);
        
        let current_bg = Color::Rgb { r, g, b };

        let text_fg = if is_light_color(r, g, b) {
            Color::Rgb { r: 10, g: 10, b: 10 } 
        } else {
            default_text_fg 
        };

        let lead_char = if i == 0 { '\u{e0b6}' } else { '\u{e0c7}' };
        node_styled.push(StyledChar { c: lead_char, fg: current_bg, bg: Color::Reset });

        let text_content = format!(" {} ", seg);
        for c in text_content.chars() {
            node_styled.push(StyledChar { c, fg: text_fg, bg: current_bg });
        }

        node_styled.push(StyledChar { c: '\u{e0c6}', fg: current_bg, bg: Color::Reset });
        
        if i < segments.len() - 1 {
            node_styled.push(StyledChar { c: ' ', fg: Color::Reset, bg: Color::Reset });
        }
        
        node_widths.push(display_width_styled(&node_styled));
        result.extend(node_styled);
    }
    (result, node_widths)
}

fn slice_styled(styled: &[StyledChar], start_width: usize, max_width: usize) -> Vec<StyledChar> {
    let mut current_width = 0;
    let mut result = Vec::new();
    let mut added_width = 0;

    for sc in styled {
        let cw = sc.c.width().unwrap_or(0);
        if current_width >= start_width {
            if added_width + cw > max_width {
                break;
            }
            result.push(*sc);
            added_width += cw;
        } else if current_width + cw > start_width {
            result.push(StyledChar { c: ' ', fg: sc.fg, bg: sc.bg });
            added_width += 1;
        }
        current_width += cw;
    }
    
    while added_width < max_width {
        result.push(StyledChar { c: ' ', fg: Color::Reset, bg: Color::Reset });
        added_width += 1;
    }
    result
}

struct PaneInfo {
    id: String,
    left: u16,
    top: u16,
    width: usize,
    height: usize,
}

fn get_panes() -> Vec<PaneInfo> {
    let mut panes = Vec::new();
    if let Ok(output) = Command::new("tmux").args(&["list-panes", "-F", "#{pane_id} #{pane_left} #{pane_top} #{pane_width} #{pane_height}"]).output() {
        if let Ok(s) = String::from_utf8(output.stdout) {
            for line in s.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() == 5 {
                    if let (Ok(left), Ok(top), Ok(width), Ok(height)) = (parts[1].parse::<u16>(), parts[2].parse::<u16>(), parts[3].parse::<usize>(), parts[4].parse::<usize>()) {
                        panes.push(PaneInfo { id: parts[0].to_string(), left, top, width, height });
                    }
                }
            }
        }
    }
    panes
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        std::process::exit(1);
    }
    
    let pane_id = &args[1];
    let clean_id = pane_id.replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let state_path = PathBuf::from(format!("/tmp/tmux_agy_{}.json", clean_id));
    let my_pane_id = env::var("TMUX_PANE").unwrap_or_default();
    
    let mut stdout = stdout();
    enable_raw_mode()?;
    execute!(stdout, Hide, Clear(ClearType::All))?;

    let mut last_mtime = SystemTime::UNIX_EPOCH;
    let mut state = State::default();
    let mut tick: usize = 0;
    
    loop {
        if let Ok(metadata) = fs::metadata(&state_path) {
            if let Ok(mtime) = metadata.modified() {
                if mtime != last_mtime {
                    last_mtime = mtime;
                    if let Ok(content) = fs::read_to_string(&state_path) {
                        if let Ok(new_state) = serde_json::from_str::<State>(&content) {
                            state = new_state;
                            tick = 0; 
                        }
                    }
                }
            }
        } else {
            break;
        }

        // Layout Auto-Fixer
        if !my_pane_id.is_empty() && tick % 15 == 0 { // Check layout every 1.5s
            let panes = get_panes();
            let parent_info = panes.iter().find(|p| p.id == *pane_id);
            let my_info = panes.iter().find(|p| p.id == my_pane_id);
            
            if let (Some(parent), Some(me)) = (parent_info, my_info) {
                // If I am NOT perfectly under my parent (same left, same width, right underneath)
                let expected_top = parent.top + parent.height as u16 + 1;
                
                if me.left != parent.left || me.width != parent.width || me.top != expected_top {
                    // Fix layout!
                    let _ = Command::new("tmux").args(&["move-pane", "-d", "-v", "-s", &my_pane_id, "-t", pane_id]).output();
                    let _ = Command::new("tmux").args(&["resize-pane", "-y", "1", "-t", &my_pane_id]).output();
                }
            }
        }

        // Adjust to parent width, default to 80 if fails
        let panes = get_panes();
        let parent_info = panes.iter().find(|p| p.id == *pane_id);
        let mut w = parent_info.map(|p| p.width).unwrap_or(80);
        
        let (my_w, _) = crossterm::terminal::size().unwrap_or((80, 1));
        if w > my_w as usize { w = my_w as usize; }
        
        let flow_text = state.flow_text.clone().unwrap_or_else(|| "⏳".to_string());
        let bg_hex = state.bg_colour.clone().unwrap_or_else(|| "#184A90".to_string());
        let fg_hex = state.fg_colour.clone().unwrap_or_else(|| "#FFFFFF".to_string());
        
        let parsed_bg = if bg_hex.starts_with('#') { bg_hex } else { "#184A90".to_string() };
        let parsed_fg = if fg_hex.starts_with('#') { fg_hex } else { "#FFFFFF".to_string() };

        let (styled_base, mut node_widths) = build_styled_string(&flow_text, &parsed_bg, &parsed_fg);
        let base_width = display_width_styled(&styled_base);
        
        let display_slice;
        if base_width > w {
            let mut gap = Vec::new();
            for _ in 0..8 {
                gap.push(StyledChar { c: ' ', fg: Color::Reset, bg: Color::Reset });
            }
            node_widths.push(8);
            
            let mut repeating = styled_base.clone();
            repeating.extend(gap);
            
            let mut long_styled = repeating.clone();
            long_styled.extend(repeating.clone());
            long_styled.extend(repeating);
            
            let current_node_index = (tick / 15) % node_widths.len(); // 1.5s jump
            
            let mut offset = 0;
            for i in 0..current_node_index {
                offset += node_widths[i];
            }
            
            display_slice = slice_styled(&long_styled, offset, w);
        } else {
            display_slice = slice_styled(&styled_base, 0, w);
        }

        queue!(stdout, MoveTo(0, 0), Clear(ClearType::CurrentLine))?;
        
        let mut cur_fg = Color::Reset;
        let mut cur_bg = Color::Reset;
        queue!(stdout, SetForegroundColor(cur_fg), SetBackgroundColor(cur_bg))?;

        for sc in display_slice {
            if sc.fg != cur_fg {
                queue!(stdout, SetForegroundColor(sc.fg))?;
                cur_fg = sc.fg;
            }
            if sc.bg != cur_bg {
                queue!(stdout, SetBackgroundColor(sc.bg))?;
                cur_bg = sc.bg;
            }
            queue!(stdout, Print(sc.c))?;
        }
        
        queue!(stdout, SetBackgroundColor(Color::Reset), SetForegroundColor(Color::Reset))?;
        let _ = stdout.flush();

        std::thread::sleep(Duration::from_millis(100));
        tick += 1;
    }
    
    Ok(())
}
