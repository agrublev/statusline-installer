#!/usr/bin/env node
// Claude Code status line. To restyle it, edit `template` below: nothing else.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import chalk from "chalk";

chalk.level = 1; // Output is piped to Claude Code, so turn colour on by hand.

// ─── TEMPLATE: edit here ────────────────────────────────────────────────────
// `d` holds the values, each "" when there is nothing to show:
//   d.ctx     context used, "8"          d.dir     folder, "~/app/src"
//   d.cost    session cost, "1.50"       d.folder  last part of it, "src"
//   d.model   "Opus"                     d.repo    "owner/name"
//   d.email   account email              d.branch  git branch
//   d.effort  "high", "on", "off"        d.fast    true in fast mode
//   d.width   terminal columns, a number (80 when unknown); past
//             d.width - 4 the row is cut. Try: d.width > 100 && d.email && ...
//   d.height  terminal rows, a number (24 when unknown)
//   d.mode    permission mode, "bypassPermissions", "plan", "default", ...
//             (needs the mode-file mod)
//   d.cache   cache-tax's line, "cache 52m left · 122k · cold costs $0.98"
//             (needs ~/.claude/cache-tax-status/cache-tax.js)
//
// 1. Style each piece: `value && chalk.style(`text ${value}`)`.
//    The `value &&` hides the piece when the value is empty.
// 2. Lay the pieces out in the last line. A hidden piece takes the text
//    in front of it away too, so no stray separators are left.
//    A line break in the layout gives a second row.
const template = (d) => {
    const ctx = d.ctx && `Ctx ${d.ctx}%`;
    const cost = d.cost && `$${d.cost}`;
    const model = `${d.model}`;
    const email = d.email && `${d.email}`;
    const fast = d.fast && `FAST -- `;
    const effort = d.effort && `${d.effort}`;
    const dir = d.dir && `${d.dir}`;
    const repo = d.repo && `${d.repo}`;
    const branch = d.branch && `${d.branch}`;
    const cache = d.cache && (/COLD|LAPSED/.test(d.cache) ? chalk.red(d.cache) : chalk.green(d.cache));
    let contentLength =
        ctx.length +
        cost.length +
        model.length +
        email.length +
        fast.length +
        effort.length +
        repo.length +
        branch.length;

    // ${Array(d.width).fill("λ")}
    //${chalk.green(" ➜  ▶ λ")}
    //line
    let sep = chalk.red("❯");

    return [
        `🚀 ${fast ? "⚡ ★ ⚡" : ""}${chalk.magenta(ctx)} ${sep} ${chalk.magentaBright(cost)}  ${sep} ${chalk.yellowBright(branch)} ${chalk.white.bgMagenta.bold(`≈ ${model} ≈`)}  ${effort === "high" ? chalk.bold.red(`⚠ ${effort}`) : chalk.green(`✔ ${effort}`)}  ${chalk.underline(email)}`,
        `${chalk.blue(dir)} ${sep} ${chalk.white.bold.underline.bgBlack(repo)}`,
        cache,
    ];
};
// ─── End of template ────────────────────────────────────────────────────────

/**
 * Template tag: joins the pieces, leaving out each empty one together with
 * the text in front of it. The first piece shown keeps the layout's opening.
 */
const line = (strings, ...pieces) => {
    const shown = pieces
        .map((piece, i) => ({ piece, before: strings[i] }))
        .filter((one) => one.piece);
    const body = shown.map((one, i) => `${i === 0 ? strings[0] : one.before}${one.piece}`);

    return `${body.join("")}${strings.at(-1)}`;
};

/** Rounds like printf: an exact half goes to the even digit. */
const round = (number, digits) => {
    const scale = 10 ** digits;
    const scaled = number * scale;
    const isTie = scaled % 1 === 0.5 && (number * 2 ** (digits + 1)) % 1 === 0;
    const even = Math.floor(scaled) + (Math.floor(scaled) % 2);

    return (isTie ? even / scale : number).toFixed(digits);
};

/** The rounded value, or '' when it is absent or not a plain number. */
const formatNumber = (value, digits) => {
    const text = String(value ?? "");
    const number = Number(text);

    return /^[0-9.]+$/.test(text) && Number.isFinite(number) ? round(number, digits) : "";
};

const parseJson = (text) => {
    try {
        return JSON.parse(text) ?? {};
    } catch {
        return {};
    }
};

/** The account email is not in the status line JSON: read the Claude config. */
const readEmail = () => {
    const folder = process.env.CLAUDE_CONFIG_DIR || process.env.HOME;
    try {
        const config = parseJson(fs.readFileSync(`${folder}/.claude.json`, "utf8"));

        return config.oauthAccount?.emailAddress || "";
    } catch {
        return ""; // No config file: the piece is left out.
    }
};

/** The repo's git folder for `cwd` (following a worktree's `.git` file), or ''. */
const findGitDir = (cwd) => {
    for (let dir = cwd; ; dir = path.dirname(dir)) {
        const dotGit = path.join(dir, ".git");
        try {
            if (fs.statSync(dotGit).isDirectory()) return dotGit;
            const link = /^gitdir: (.+)$/m.exec(fs.readFileSync(dotGit, "utf8"));
            return link ? path.resolve(dir, link[1].trim()) : "";
        } catch {
            if (dir === path.dirname(dir)) return "";
        }
    }
};

/** Reads the branch from HEAD without starting git; undefined when unsure. */
const readBranchFast = (cwd) => {
    const gitDir = findGitDir(cwd);
    if (!gitDir) return "";
    try {
        const head = fs.readFileSync(path.join(gitDir, "HEAD"), "utf8").trim();
        if (/^[0-9a-f]{40,64}$/.test(head)) return ""; // Detached HEAD.
        const ref = /^ref: refs\/heads\/(.+)$/.exec(head);

        return ref ? ref[1] : undefined;
    } catch {
        return undefined;
    }
};

/** '' outside a repo, on a detached HEAD, or when the folder is gone. */
const readBranch = (cwd) => {
    if (!cwd || !fs.existsSync(cwd) || !fs.statSync(cwd).isDirectory()) return "";
    const fast = readBranchFast(cwd);
    if (fast !== undefined) return fast;
    try {
        return execFileSync(
            "git",
            ["-C", cwd, "--no-optional-locks", "symbolic-ref", "--short", "-q", "HEAD"],
            { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] },
        ).trim();
    } catch {
        return ""; // git exits non-zero when there is no branch to name.
    }
};

/** Shows the home folder as ~. */
const shortenHome = (cwd, home) => {
    if (!home) return cwd;
    if (cwd === home) return "~";

    return cwd.startsWith(`${home}/`) ? `~${cwd.slice(home.length)}` : cwd;
};

const readEffort = (data) => {
    if (data.effort?.level) return data.effort.level;
    if (data.thinking?.enabled === true) return "on";

    return data.thinking?.enabled === false ? "off" : "";
};

const MODES = ["default", "acceptEdits", "plan", "bypassPermissions", "dontAsk", "auto"];

/** The permission mode the mode-file mod saved for this session, or ''. */
const readMode = (sessionId) => {
    if (!/^[\w-]+$/.test(sessionId ?? "")) return "";
    try {
        const mode = fs.readFileSync(
            `${process.env.HOME}/.claude/statusline-mode/${sessionId}`,
            "utf8",
        );

        return MODES.includes(mode) ? mode : "";
    } catch {
        return ""; // Nothing saved yet: the piece is left out.
    }
};

const CACHE_TAX = `${process.env.HOME}/.claude/cache-tax-status/cache-tax.js`;

/** cache-tax's one line for this session, or '' when it is not installed or fails. */
const readCacheTax = (input) => {
    if (!fs.existsSync(CACHE_TAX)) return "";
    try {
        return execFileSync(process.execPath, [CACHE_TAX, "--statusline"], {
            input,
            encoding: "utf8",
            timeout: 2000,
            stdio: ["pipe", "pipe", "ignore"],
        }).trim();
    } catch {
        return ""; // Crashed or too slow: the row is left out.
    }
};

/** Turns Claude Code's JSON into the plain values the template reads. */
const readValues = (data) => {
    const cwd = data.workspace?.current_dir || data.cwd || "";
    const repo = data.workspace?.repo;

    return {
        ctx: formatNumber(data.context_window?.used_percentage, 0),
        cost: formatNumber(data.cost?.total_cost_usd, 2),
        model: data.model?.display_name || "Claude",
        email: readEmail(),
        fast: data.fast_mode === true,
        effort: readEffort(data),
        dir: shortenHome(cwd, process.env.HOME),
        folder: cwd.split("/").filter(Boolean).pop() || "",
        repo: repo ? `${repo.owner || ""}/${repo.name || ""}` : "",
        branch: readBranch(cwd),
        // Claude Code sets COLUMNS and LINES on each run; stdout is a pipe and has no size.
        width: Number(process.env.COLUMNS) || 80,
        height: Number(process.env.LINES) || 24,
        // mode: readMode(data.session_id),
    };
};

let input = "";
process.stdin.setEncoding("utf8");
process.stdin.on("data", (chunk) => (input += chunk));
process.stdin.on("end", () => {
    const values = { ...readValues(parseJson(input)), cache: readCacheTax(input) };
    for (const row of template(values)) {
        if (row) console.log(row);
    }
});
