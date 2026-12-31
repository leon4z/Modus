# Home

[简体中文](./dashboard.zh-CN.md)

Home shows the agents Modus manages and anything that needs your attention.

## Needs attention

This list appears only when Modus finds a definite problem. Home never changes a file. Each button takes you to where you can fix it. Skills open over Home, so closing one brings you back. Problems of the same kind share one row, which you can expand.

| Problem | What the button does |
| --- | --- |
| A Skill's symlink is broken | Opens the Skill so you can remove the broken link. |
| Skills with the same name have different content | Compares the copies. Choose **Ignore** to hide it until one of them changes. |
| An agent's hook points to a missing script, a script without permission to run, or repeats another. | Opens that agent, where the hook is explained. Choose **Ignore** to hide it until its hooks change. |
| Global rules are out of sync or were changed elsewhere | Opens Rules, where you can review the differences first. |
| A path you set for an agent does not exist, or its configuration folder cannot be read | Opens that agent in Settings. An agent you installed but have not opened yet is not listed. |
| A configuration or MCP file cannot be read | Opens the Agents page at its config files, or the MCP page. |

## Agents

Home counts the rules, Skills, MCP servers and hooks each agent can use, including those from plugins, along with the plugins that are on and its configuration files. For a built-in agent, the numbers match the [Agents page](./agents.md) without a project, and selecting one opens that section. For an agent you added yourself, Home counts the files Modus found. **Config** opens the Agents page, and each other number opens its own page.

Choose **Cards** or **Table** under **Home view** in Settings. Both mark agents with a problem of their own, and the number matches the list at the top of that agent's page. Different versions of a Skill are not counted there, because each agent still works with the copy it has.

A zero means Modus found nothing the agent can use in the supported files on this Mac. The agent itself may still have the feature.
