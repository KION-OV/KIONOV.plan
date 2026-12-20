// Nur lesend. Keine Projektdateien oder lokalen Dateinamen an GitHub senden.
const { execFileSync } = require("node:child_process")
const { resolve } = require("node:path")
const cwd = resolve(__dirname, "../..")
function run(program, ...args) {
  return execFileSync(program, args, {
    cwd, encoding: "utf8", timeout: 30000, windowsHide: true,
    env: { ...process.env, GIT_TERMINAL_PROMPT: "0", GH_PROMPT_DISABLED: "1" },
    stdio: ["ignore", "pipe", "pipe"]
  }).trimEnd()
}
const git = (...args) => run("git", ...args)
const lines = text => text.split(/\r?\n/).filter(Boolean)
const origin = "https://github.com/KION-OV/plan.git"
function check() {
  if (git("remote", "get-url", "--all", "origin") !== origin ||
      git("remote", "get-url", "--push", "--all", "origin") !== origin ||
      run("gh", "api", "--hostname", "github.com", "repos/KION-OV/plan", "--jq", ".private") !== "true")
    throw Error("Privates GitHub-Ziel nicht bestätigt.")
  const remote = new Map(lines(git("-c", "credential.helper=", "-c",
    "credential.helper=!gh auth git-credential", "ls-remote", "--heads", "origin"))
    .map(row => row.split("\t").reverse()))
  const branch = git("branch", "--show-current")
  if (!branch) throw Error("Der aktuelle Commit liegt auf keinem ausgecheckten Zweig.")
  for (const row of lines(git("for-each-ref", "--format=%(objectname) %(refname)", "refs/heads/"))) {
    const [sha, ref] = row.split(" ")
    const name = ref.slice("refs/heads/".length)
    if (remote.get(ref) !== sha) {
      console.error(name, "lokal", sha, "GitHub", remote.get(ref) || "Zweig fehlt")
      process.exitCode = 1
    } else console.log(name, sha, "identisch")
  }
  const pending = git("status", "--porcelain=v1", "--untracked-files=all")
  if (pending) {
    console.error("Lokale Änderungen außerhalb des letzten Commits:\n" + pending)
    process.exitCode = 1
  }
  if (git("stash", "list", "--format=%H")) {
    console.error("Lokale Änderungen im Git-Stash prüfen.")
    process.exitCode = 1
  }
}
try { check() } catch (error) {
  console.error(error.status !== undefined ? "Git oder GitHub nicht erreichbar. Anmeldung und Verbindung prüfen." : error.message)
  process.exitCode = 2
}
