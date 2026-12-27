# Quick start

## Install Mesa

[Download Mesa for macOS](/download), open the disk image and drag Mesa to Applications. Use macOS 14 or later. Sign in to Claude Code, Codex or Antigravity CLI on the same Mac.

Open Mesa and follow setup. Choose a folder for your Markdown vault, install tmux if needed and review the session hooks. Obsidian is optional. Add a local repository as a project.

## Run your first session

1. Select the project in the sidebar and start a session. Choose an agent you have signed in to.
2. Try **Find the test that covers login. Explain what it checks before editing anything.**
3. Open Chat to inspect the reply and the commands behind it. If the agent asks for permission, read the command before allowing it.
4. Save a decision about the project in [the vault](/docs/vault). Open a new session and ask it to find that note.

## Add a bot

Open **Bots**, choose **+** and give your bot one job. Try **Summarize the failing checks on this project's open pull requests.** Ask it in Mesa first. Then [connect Slack](/docs/bots#connect-slack) to ask in a channel.

## Use the command line

The Mac app includes the same CLI it uses for every action. To put it on your PATH if you use ~/.local/bin, run the following in Terminal.

    mkdir -p ~/.local/bin
    ln -s /Applications/Mesa.app/Contents/MacOS/mesa ~/.local/bin/mesa
    mesa doctor
    mesa sessions --json

On Linux, [install the CLI](/download#linux) on the machine where you want the work to run.
