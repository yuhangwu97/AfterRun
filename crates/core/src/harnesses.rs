//! Built-in macOS harness locations. Relative paths only, never shell input.
//! Sources and coverage limits are recorded in docs/HARNESSES.md.
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Harness {
    pub id: &'static str,
    pub label: &'static str,
    pub roots: Vec<&'static str>,
}

pub(crate) const CODEX_LOGS: &str = "Library/Logs/com.openai.codex";

// The five original presets are subdivided by rules/*.yaml. The first
// field in each pair is its existing YAML base key.
struct Original(
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const ORIGINAL: &[Original] = &[
    Original(
        "codex",
        "Codex",
        &[
            ("codex", ".codex"),
            ("codex_logs", CODEX_LOGS),
            ("codex_desktop", "Library/Application Support/Codex"),
        ],
    ),
    Original("claude", "Claude Code", &[("claude", ".claude")]),
    Original(
        "cursor",
        "Cursor",
        &[
            ("cursor_home", ".cursor"),
            ("cursor", "Library/Application Support/Cursor"),
        ],
    ),
    Original(
        "opencode",
        "OpenCode",
        &[
            ("opencode", ".local/share/opencode"),
            ("opencode_cache", ".cache/opencode"),
        ],
    ),
    Original("gemini", "Gemini CLI", &[("gemini", ".gemini")]),
];

pub(crate) fn yaml_base(key: &str) -> Option<&'static str> {
    ORIGINAL
        .iter()
        .flat_map(|p| p.2)
        .find_map(|&(base, path)| (key == base).then_some(path))
}

// Stable group suffix, category, literal directory below the current home.
// A category explains disk use. It never authorizes removal.
type Location = (&'static str, &'static str, &'static str);
pub(crate) struct Preset(pub &'static str, pub &'static str, pub &'static [Location]);
pub(crate) const READ_ONLY: &[Preset] = &[
    Preset("aider", "Aider", &[("cache", "cache", ".aider/caches")]),
    Preset("cline", "Cline", &[
        ("logs", "logs", ".cline/data/logs"),
        ("sessions", "sessions", ".cline/data/sessions"),
        ("db", "state", ".cline/data/db"),
        ("legacy", "sessions", ".cline/data/tasks"),
        ("vscode", "sessions", "Library/Application Support/Code/User/globalStorage/saoudrizwan.claude-dev/tasks"),
    ]),
    Preset("roo", "Roo Code", &[
        ("skills", "extensions", ".roo/skills"),
        ("vscode", "sessions", "Library/Application Support/Code/User/globalStorage/rooveterinaryinc.roo-cline/tasks"),
    ]),
    Preset("kilo", "Kilo Code", &[
        ("logs", "logs", ".local/share/kilo/log"),
        ("repos", "worktrees", ".local/share/kilo/repos"),
        ("vscode", "sessions", "Library/Application Support/Code/User/globalStorage/kilocode.kilo-code/tasks"),
    ]),
    Preset("continue", "Continue", &[
        ("logs", "logs", ".continue/logs"),
        ("sessions", "sessions", ".continue/sessions"),
        ("index", "state", ".continue/index"),
    ]),
    Preset("windsurf", "Windsurf", &[("workflows", "extensions", ".codeium/windsurf/global_workflows")]),
    Preset("copilot", "GitHub Copilot CLI", &[
        ("sessions", "sessions", ".copilot/session-state"),
        ("logs", "logs", ".copilot/logs"),
    ]),
    Preset("amp", "Amp", &[("skills", "extensions", ".config/amp/skills")]),
    Preset("qwen", "Qwen Code", &[("history", "checkpoints", ".qwen/tmp")]),
    Preset("goose", "Goose", &[
        ("sessions", "sessions", ".local/share/goose/sessions"),
        ("logs", "logs", ".local/state/goose/logs"),
        ("desktop", "logs", "Library/Application Support/Goose/logs"),
    ]),
    Preset("droid", "Droid", &[
        ("sessions", "sessions", ".factory/sessions"),
        ("skills", "extensions", ".factory/skills"),
    ]),
    Preset("pi", "Pi", &[("sessions", "sessions", ".pi/agent/sessions")]),
    Preset("openclaw", "OpenClaw", &[
        ("agents", "state", ".openclaw/agents"),
        ("logs", "logs", ".openclaw/logs"),
    ]),
    Preset("kiro", "Kiro", &[
        ("logs", "logs", "Library/Application Support/Kiro/logs"),
        ("agents", "extensions", ".kiro/agents"),
    ]),
    // Child roots get the first claim, before the Gemini CLI rollup.
    Preset("antigravity", "Antigravity", &[
        ("app", "state", ".gemini/antigravity"),
        ("cli", "state", ".gemini/antigravity-cli"),
        ("ide", "state", ".gemini/antigravity-ide"),
    ]),
    Preset("trae", "TRAE", &[("sessions", "sessions", ".trae/cli/sessions")]),
    Preset("zed", "Zed", &[
        ("logs", "logs", "Library/Logs/Zed"),
        ("cache", "cache", "Library/Caches/Zed"),
        ("db", "state", "Library/Application Support/Zed/db"),
    ]),
    Preset("junie", "Junie", &[
        ("logs", "logs", ".junie/logs"),
        ("sessions", "sessions", ".junie/sessions"),
    ]),
    Preset("crush", "Crush", &[("data", "state", ".local/share/crush")]),
    Preset("hermes", "Hermes Agent", &[("logs", "logs", ".hermes/logs")]),
    Preset("kimi", "Kimi CLI", &[
        ("sessions", "sessions", ".kimi/sessions"),
        ("imports", "sessions", ".kimi/imported_sessions"),
        ("logs", "logs", ".kimi/logs"),
    ]),
    Preset("vibe", "Mistral Vibe", &[("logs", "logs", ".vibe/logs")]),
    Preset("codebuddy", "CodeBuddy", &[
        ("projects", "sessions", ".codebuddy/projects"),
        ("sessions", "sessions", ".codebuddy/sessions"),
        ("history", "checkpoints", ".codebuddy/file-history"),
        ("logs", "logs", ".codebuddy/logs"),
    ]),
    Preset("iflow", "iFlow CLI", &[("history", "state", ".iflow/tmp")]),
    Preset("qoder", "Qoder", &[("projects", "sessions", ".qoder/projects")]),
    Preset("devin", "Devin", &[("plans", "state", ".devin/plans")]),
    Preset("openhands", "OpenHands", &[("sessions", "sessions", ".openhands/conversations")]),
    Preset("auggie", "Auggie", &[("agents", "extensions", ".augment/agents")]),
];

/// Return defaults only. Listing the catalog never opens user directories.
pub fn catalog() -> Vec<Harness> {
    ORIGINAL
        .iter()
        .map(|&Original(id, label, locations)| Harness {
            id,
            label,
            roots: locations.iter().map(|&(_, path)| path).collect(),
        })
        .chain(
            READ_ONLY
                .iter()
                .map(|&Preset(id, label, locations)| Harness {
                    id,
                    label,
                    roots: locations.iter().map(|&(_, _, path)| path).collect(),
                }),
        )
        .collect()
}
