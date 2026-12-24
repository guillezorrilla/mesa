# ADR-0060: Mesa makes a machine at Amazon and Microsoft the way it does at Google, and offers no other cloud

Status: accepted, amends ADR-0058 (one cloud) and ADR-0055 (what `ssh` is told for a machine Mesa made)
Date: 2026-12-24

## Context

At Google Mesa makes and deletes a machine itself (ADR-0058). For AWS, Azure and Hetzner there was a guide of about twenty steps. A step left out could leave SSH open to the internet, or a machine that costs. #1661 asked for three steps there too, by one text that a person pastes in the cloud's own terminal, so that Mesa needs no sign-in. The owner saw that built and chose otherwise on 2026-12-24: the same steps at every cloud, with a sign-in, and no Hetzner.

## Decision

- **All that ADR-0058 says holds here too**: the cloud's own program (`aws`, `az`) with a folder of Mesa's own for its sign-in (`~/.mesa/.aws`, `~/.mesa/.azure`), only reads before Create, only a person, written down first with a mark, one part at a time, "gone" only when it was read there. One set of steps, pages and words serves the three (`machines/cloud/`), and each cloud is one implementation of the trait `Cloud`.
- **SSH goes straight to the machine, and only this Mac's address reaches it.** The gateways of these clouds cost by themselves or need the sign-in, and one at Amazon lasts twelve hours at most: a machine that is shut every morning is no use. The rule is there before the machine is. The Mac asks Amazon's checkip.amazonaws.com which address it has, only when a rule is written, past any proxy, as SSH goes past it, and takes nothing but one public IPv4 address. The page says so.
- **An address that changes is let in again by the person**: `mesa machines let-in <name>`, and the same in Settings, Machines. It takes out every rule of the machine's network that reaches SSH, also one a person added there, writes the one for this Mac, signs in when that is needed, and reads the machine's own address again. The machine's key stays under the name Mesa gave it, by `HostKeyAlias`, so a new address is no new machine.
- **What a machine answers with is read from the cloud**: at Amazon from its console, at Microsoft with a command that runs on it. When neither says it in time, the person is asked about the fingerprint.
- **A way to pay is looked for before anything is asked.** At Amazon: the account's state and an active payment method. What a sign-in may not read stays open, as Amazon then refuses the machine itself. At Microsoft: an active subscription, and with more than one it asks which.
- **The account is checked before each step at Amazon.** Another account would show no machine, and Mesa would take one that costs for gone. At Microsoft the subscription is in each call, and `az` refuses one that the sign-in does not have.
- **One that lost its mark is not gone.** At Amazon the machine is looked for by its id too, and one without the mark is left as it is and said to cost.
- **Nothing on the machine reaches the cloud account**: no role, no identity. Amazon's metadata takes only tokens. Mesa's key is the one way in, with no password.
- **No default that bills more.** Amazon's t3 machines may use more than their share of the processor for extra money by default, so theirs is set to `standard`. No fixed address is reserved at Amazon. At Microsoft all of it is in one resource group with the mark, which goes as a whole, also with what others put there. The question before the delete says so.
- **Hetzner is not offered.** It has no sign-in in the browser for a program, only a token that a person makes and copies by hand, so it cannot have the same steps. A server there is connected like any computer, by its address.

## Considered

- **One text to paste**: no sign-in for Mesa to hold, but other steps than at Google, and Mesa cannot see or delete what was made.
- **Session Manager or Bastion as the gateway**: no open port, but a program more to install at Amazon with a sign-in every twelve hours, and at Microsoft a bill of its own.
- **A network open to all, with the key alone**: no rule to change when the address does, and a machine that anybody can knock at.

## Consequences

- A person needs the cloud's own program. Mesa says where to get it, as at Google. Signing in at Amazon needs version 2.32 of `aws`, and cannot be done with an IAM Identity Center user.
- Deleting at Amazon mostly begins with a sign-in, which the same button does.
- Behind an address that many share, such as an office's, all of them reach SSH on the machine, where only Mesa's key opens it.
- The machine at Amazon is in the account's default network. What is there and lets in that whole network can be reached from the machine.
- Signing in with another account at Amazon or Microsoft takes the earlier sign-in off this Mac.
- An account that has no default network in a place at Amazon has to choose another place.
- The sign-ins are files of `aws` and `az`, which any program that runs as the user can read, as with those programs themselves.

## Evidence

`rust/mesa-cli/tests/app_machine_clouds.rs`, with stand-ins for `aws` and `az` that keep what is made and every call: a whole run and its deletion, each way of not paying, refusals, a cut at each command, another account, an address somebody kept, a tag that was changed, a new address, and a key the cloud does not say.

**Not run at Amazon or Microsoft yet.** The commands and options are from their docs and the source of their programs, read on 2026-12-24. The docs do not have all the texts of refusals: Mesa knows several by their words and shows the others as they came.
