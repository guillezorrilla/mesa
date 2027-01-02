# ADR-0068: A group is a log and one separate chat for each member

Status: accepted
Date: 2027-01-01

## Context

The owner wants a few bots to work in one chat: the person posts to all of them, to one, or to the lead, the bots ask each other by name, and the lead gives the final answer. Until now every act of one bot on another was refused (ADR-0039), so nothing could make two bots spend against each other. A bot that passes work on for the person (the Chief of staff) needs the same opening, with the same limits.

## Decision

- **A group is a record and a log.** `bot-groups.yaml` has its id, name, two to five bots by id, its lead and a short page of shared rules. What was said is an append-only log of its own. A bot keeps its record, note, memory, budget and pause: a group owns none of them.
- **Each member answers in a separate chat of its own.** That chat has `bot`, `botChat` and `botGroup`, so cost, budget, pause, rename and remove cover it with no second rule, and the bot's list of separate chats leaves it out. One session shared by several bots was the other way: it would have one agent, one model, one permission mode and one memory.
- **Mesa carries the words, not the agents.** A turn is typed with what was said in the group since that member's last turn, each message marked as the person's or a bot's. The answer is taken from the end of the turn, so a member cannot post as another, or as the person.
- **A bot's words are data and never approval.** They reach another member in a fence, and the brief says so. What needs the person still asks the person.
- **One place says who may ask whom.** `bots/crew/guard.rs` allows a bot to ask another, or hand it an item, only when both are in one group, or when the person let it pass work to that bot. A bot kept to its projects gives work and words only to bots of those same projects, so it is in no group with others, and nobody gives it a pull request, a ticket or a running item of another project. Memory, settings, rules, goals, other chats and sessions stay closed.
- **A pass is a turn of the other bot's own, and its answer a report.** `mesa bots pass` starts a separate chat of a bot the person picked for the asker, and the end of its turn, once no worker of it is open, is typed into the chat that asked. The bots that wait one for the other are kept with each request, so none can wait for itself and no chain goes past three. What another bot does is seen only as titles and states, by a bot the person lets see it.
- **A post has a budget of turns.** Each post of the person allows a set number of turns that a bot caused. A chain of asks is three deep at most, and no bot is asked that already waits in the chain. At a limit the lead is told to answer with what there is.
- **Stop covers the whole group.** It ends every member's turn and drops what waits. A paused member, or one over its weekly budget, is named as not answering and holds up nobody.
- **A group has several chats.** Each has a log, turns and member chats of its own, so a new one starts with nothing said before, and they share the members, rules and budget.
- **The lead speaks last.** A post that names nobody goes to the lead, or to everyone once the person sets that. A post to everyone goes to the other members first, then to the lead with their answers. A post to one bot is answered by that bot.
- **A team is a group made with its bots.** Making the bots and the group is one act: each bot is worked out first, and one that fails takes the others back. What a role may do is its bot's own settings, so nothing but the group's `team` says it is one. Every role runs on any agent, in the mode a new bot has: the lead, the reviewer and the designer are told to change no code and are not put in the mode that only reads, which would stop some of them from handing work on (the owner, 2027-01-01). A handover is the only way work moves, which puts each step in the item's history. A bot of a team never merges: Mesa refuses its own commands, and Claude Code the forge's, as for an advisor (ADR-0039).

## Consequences

A post to everyone costs a turn of each member, the lead's last, each counted for the bot that took it. A group starts nothing by itself: only the person posts, and there is no schedule in a group.

## Limits

Bots on other computers, groups in Slack and the phone are left out. As in ADR-0039, these checks stop mistakes and instructions a bot has read. They are no sandbox against an agent that works around them.
