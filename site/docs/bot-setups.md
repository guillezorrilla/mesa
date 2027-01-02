# Bot setups

Five setups that people build often, from **New bot** to a first finished piece of work. Each needs only what it names. A bot's rules start off unless the template says otherwise, and nothing merges, ships or sends without you.

## A chief of staff over other bots

1. Make the bots that do the work first, each with its own project and a one-line purpose.
2. Make one more from **Chief of staff**. In its settings, open **Other bots**, let it see how they stand, and tick each bot it may pass a request to. It can do neither before you do this.
3. Turn on its morning rule under **Schedule**. Until then, ask it for the brief in its chat.

Ask it for something one of the others does. That bot works in a chat of its own, the answer comes back to the chief of staff, and a decision for you waits in **Needs you**. A bot refuses what is outside its purpose, and the chief of staff tells you why.

## A dev team

1. In **New bot**, choose **A team**, then **Dev team**. Pick the project, and remove the roles you do not need.
2. Open the developer's settings, then **Workers**, and choose the model its workers run on. They write the code, so they are most of the cost.
3. Write the change in the team's chat, with what done means.

The lead hands it over, the developer's worker opens a pull request, and the reviewer and the tester check its newest commit. A finding goes back to the developer. You merge.

## Many bots over several clients

1. Register each client's projects. Make the bots with their project, and turn on **Only these projects** in their **Project** settings.
2. In the **Bots** menu, turn on **Group by project**.
3. Search the list for a name, or press Cmd+K from anywhere.

Mesa refuses such a bot a worker, a rule or a ticket change in another client's project. Its agent can still read other folders on this Mac, so keep what a client must not share on another account.

## A release

1. Make bots from **Pull request review**, **Acceptance tester**, **Release assistant** and **Release watcher**, all on the same project.
2. Put the acceptance criteria in the pull request or its ticket. The tester checks those, and nothing else.
3. Turn on their rules when you trust what they say. A rule starts with what happens next, never with an old merge or tag.

None of them merges, tags or deploys. Connect your error tracker to the watcher's agent: without it, the watcher says that it cannot call the release healthy.

## Personal work

1. Make a bot from **Personal assistant**, **Hiring**, **Research**, **Finance** or **Content**. None needs a project.
2. In its settings, open **Apps it can use**, and turn off what it does not need. Mail, a calendar or a drive has to be connected in its agent first.
3. Ask once in its chat, read the answer, then turn on its rule under **Schedule**.

Without the app it needs, a bot says what it could not read and does the rest.

## Keep the cost down

Set the model in **Agent and model** and, for a bot that uses workers, in **Workers**. Start a fresh chat after you change what its workers run on. Your agent reads your own notes too, such as `~/.claude/CLAUDE.md`. A line there like "use Sonnet for research" has a small bot start helpers on the dearer model. Check with `mesa bots usage scout`, which lists each model.
