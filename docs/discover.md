# Discover

Discover helps you find new Skills and check them before you add them.

## Find a Skill

- **Browse** a list of Skills chosen by Modus and grouped by what they are for, such as documents, design or deployment.
- **Search** by name or topic. Results come from [skills.sh](https://skills.sh) and show how often each Skill has been installed.
- **Paste a link** to a GitHub repository, a folder in it, or a page on skills.sh. `owner/repository` works too. Only public repositories can be opened.

## Check it first

Select a Skill to read all of its files. Viewing never adds anything. You can translate documents, or open the original on GitHub. Images in a document are shown as text, so their hosts are not contacted.

Modus points out:

- Scripts and programs that an agent may run.
- Commands in `SKILL.md` that run as soon as an agent loads the Skill.
- Links that will not be added.
- Skills on your Mac with the same name, and whether their content is the same. Choose **Compare** to see the differences.

These notes are facts about the files, not a safety rating. Read a Skill from an author you do not know before you add it.

## Add it

Choose **Add** on a Skill in the list, then where to put it:

- **Shared folder** puts one copy in `~/.agents/skills/` for every agent that reads it. For other agents, link it afterwards on the [Skills](./skills.md) page.
- **Selected agents** puts a separate copy in the folder of each agent you select.

Modus adds the version you just viewed once GitHub confirms it is current. If there is a newer one, the window says so and lets you view it first. The same notes about scripts and matching names appear before you confirm. It never replaces a Skill with the same name. To use a newer version, delete the old one on the Skills page and add it again.

## Privacy

Search terms are sent to skills.sh. Opening a repository downloads it from GitHub. Nothing is sent before you search, open or add something, and links you paste are not sent to skills.sh. No account is needed.

Modus keeps downloaded repositories on your Mac, up to 200 MB, so they open at once next time. It then asks GitHub whether there is a newer version.
