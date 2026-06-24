const { execSync, spawn } = require('child_process');
const fs = require('fs');
const path = require('path');

// ─── Logging ───────────────────────────────────────────────
function writeLog(msg) {
  try {
    const timestamp = new Date().toISOString();
    fs.appendFileSync('/tmp/agy_tmux.log', `[${timestamp}] ${msg}\n`);
  } catch (e) {}
}

function runCmd(cmd) {
  try {
    return execSync(cmd, { encoding: 'utf8', stdio: 'pipe' }).trim();
  } catch (e) {
    return '';
  }
}

// ─── Pane identification ───────────────────────────────────
function getPaneId() {
  return process.env.TMUX_PANE || runCmd("tmux display-message -p '#{pane_id}'") || '%0';
}

function getStatePath(paneId) {
  const cleanId = paneId.replace(/[^a-zA-Z0-9]/g, '_');
  return `/tmp/tmux_agy_${cleanId}.json`;
}

// ─── Color palette (HEX) ───────────────────────────────────
const COLOR_PALETTE = [
  ['#E36464', '#FFFFFF'], 
  ['#184A90', '#FFFFFF'], 
  ['#2E8B57', '#FFFFFF'], 
  ['#8A2BE2', '#FFFFFF'], 
  ['#D2691E', '#FFFFFF'], 
  ['#008080', '#FFFFFF'], 
  ['#4B0082', '#FFFFFF'], 
  ['#B22222', '#FFFFFF'], 
];

function pickColor() {
  const usedBgs = new Set();
  try {
    const stateFiles = fs.readdirSync('/tmp').filter(f => f.startsWith('tmux_agy_') && f.endsWith('.json'));
    for (const f of stateFiles) {
      try {
        const data = JSON.parse(fs.readFileSync(path.join('/tmp', f), 'utf8'));
        if (data.bgColour && typeof data.bgColour === 'string') usedBgs.add(data.bgColour);
      } catch (e) {}
    }
  } catch (e) {}
  const available = COLOR_PALETTE.filter(([bg]) => !usedBgs.has(bg));
  const pool = available.length > 0 ? available : COLOR_PALETTE;
  return pool[Math.floor(Math.random() * pool.length)];
}

function toNounForm(text) {
  if (!text) return text;
  let result = text.trim();
  result = result.replace(/[\s.!?…]+$/, '');
  const multiWord = [ /\s*(만들고\s*싶어)$/, /\s*(하고\s*싶어)$/, /\s*(되게\s*해줘)$/, /\s*(도록\s*해줘)$/, /\s*(되게\s*해)$/, /\s*(해보고\s*보고해)$/ ];
  for (const p of multiWord) {
    if (p.test(result)) return result.replace(p, '').trim() || text;
  }
  const single = [ /\s*(해줘|해주세요|해줄래|해줄게|해야해|해봐)$/, /\s*(만들어줘|만들어|알려줘|보여줘|가져와)$/, /\s*(시켜줘|올려줘|내려줘|바꿔줘|고쳐줘|넣어줘|빼줘|지워줘|찾아줘)$/, /\s*(진행해|실행해|적용해|수정해|구현해|보고해|검토해|확인해|분석해|파악해)$/ ];
  for (const p of single) {
    if (p.test(result)) return result.replace(p, '').trim() || text;
  }
  return result;
}

function getSessionInfo(conversationId, paneId) {
  const logPath = `/root/.gemini/antigravity-cli/brain/${conversationId}/.system_generated/logs/transcript.jsonl`;
  let flowItems = [];
  if (!fs.existsSync(logPath)) return { flowText: '새 대화' };

  try {
    const lines = fs.readFileSync(logPath, 'utf8').trim().split('\n');
    let checkpointTitle = '';
    
    for (const line of lines) {
      if (!line) continue;
      try {
        const obj = JSON.parse(line);
        if (obj.type === 'CHECKPOINT' && obj.content && !checkpointTitle) {
          const match = obj.content.match(/1\.\s+(.+)/);
          if (match && match[1]) checkpointTitle = match[1].trim();
        }
        if (obj.type === 'USER_INPUT' && obj.content) {
          let raw = obj.content;
          const reqMatch = raw.match(/<USER_REQUEST>\s*([\s\S]*?)\s*<\/USER_REQUEST>/);
          if (reqMatch) raw = reqMatch[1];
          const cleaned = raw.replace(/<[^>]+>/g, '').replace(/\{\{[^}]*\}\}/g, '')
             .replace(/The current local time is:[^\n]*/g, '').replace(/root@[^\s#$]+[#$]\s*/g, '')
             .replace(/\s+/g, ' ').trim();
          if (cleaned.length > 2) flowItems.push(toNounForm(cleaned));
        }
      } catch (e) {}
    }
    if (flowItems.length === 0 && checkpointTitle) flowItems.push(checkpointTitle);
  } catch(e) {}

  if (flowItems.length === 0) return { flowText: '새 대화' };
  return { flowText: flowItems.join(' ❯ ') };
}

function loadState(statePath) {
  try { if (fs.existsSync(statePath)) return JSON.parse(fs.readFileSync(statePath, 'utf8')); } catch (e) {}
  return null;
}
function saveState(statePath, state) {
  try { fs.writeFileSync(statePath, JSON.stringify(state, null, 2)); } catch (e) {}
}

const RUST_BIN = '/root/.gemini/scripts/agy-marquee/target/release/agy-marquee';

function ensureRustPane(paneId) {
  if (!fs.existsSync(RUST_BIN)) return;

  // Clean up global marquee if it exists
  const allPanes = runCmd(`tmux list-panes -a -F "#{pane_id}:#{pane_start_command}"`).split('\n');
  for (const p of allPanes) {
      if (p.includes('agy-marquee global')) {
          const target = p.split(':')[0];
          runCmd(`tmux kill-pane -t "${target}"`);
      }
  }

  const panes = runCmd(`tmux list-panes -t "${paneId}" -F "#{pane_id}:#{pane_start_command}"`).split('\n');
  let hasRustPane = false;
  for (const p of panes) {
    if (p.includes('agy-marquee') && p.includes(`'${paneId}'`)) {
      hasRustPane = true;
      break;
    }
  }
  if (!hasRustPane) {
    runCmd(`tmux split-window -l 1 -v -d -t "${paneId}" "${RUST_BIN} '${paneId}'"`);
  }
}

function init() {
  const paneId = getPaneId();
  const statePath = getStatePath(paneId);
  const existing = loadState(statePath);

  let bgColour, fgColour;
  if (existing?.bgColour && existing?.fgColour) {
    bgColour = existing.bgColour;
    fgColour = existing.fgColour;
  } else {
    const [bg, fg] = pickColor();
    bgColour = bg;
    fgColour = fg;
  }

  saveState(statePath, { paneId, bgColour, fgColour, flowText: '새 대화' });
  ensureRustPane(paneId);
}

function update(conversationId) {
  const paneId = getPaneId();
  if (!conversationId) return;

  const statePath = getStatePath(paneId);
  const existing = loadState(statePath);

  let bgColour, fgColour;
  if (!existing || typeof existing.bgColour === 'number') {
    const [bg, fg] = pickColor();
    bgColour = bg; fgColour = fg;
  } else {
    bgColour = existing.bgColour;
    fgColour = existing.fgColour;
  }

  const { flowText } = getSessionInfo(conversationId, paneId);
  saveState(statePath, { paneId, bgColour, fgColour, flowText });
  
  ensureRustPane(paneId);
}

function reset() {
  const paneId = getPaneId();
  const statePath = getStatePath(paneId);

  try { fs.unlinkSync(statePath); } catch (e) {}
}

const action = process.argv[2];
const argId = process.argv[3];

if (action === 'daemon') process.exit(0);

if (action === 'init') init();
else if (action === 'update') update(argId);
else if (action === 'reset') reset();
else console.log('Usage: node tmux_manager.cjs [init|update|reset] [conversationId]');
