---
description: "LangChain vs LlamaIndex GitHub stars: which leads? LangChain, 151,335 to 53,425 on December 29, 2026. Compare growth, scope and commits before you pick one."
faq:
  - answer: "You can use LlamaIndex with LangChain in the same project. LlamaIndex's documentation says it provides tool abstractions for a LangChain agent and a memory module. With the tool route, a LangChain agent can query data that you have indexed in LlamaIndex."
    question: Can I use LlamaIndex with LangChain in the same project?
  - answer: No reliable date can be given for LlamaIndex passing LangChain in GitHub stars. Any projection assumes both repositories keep their recent pace, which can change. Compare the stars each gained over the same window, then repeat the reading with a later window.
    question: When will LlamaIndex pass LangChain in GitHub stars?
  - answer: "A repository's star count can go down when people remove their stars. GitHub's documentation describes how to unstar a repository you previously starred. If removals outnumber new stars during a period, the total at the end is lower than at the start."
    question: "Can a repository's star count go down?"
publishDate: "2027-01-01"
tags:
  - langchain
  - llamaindex
  - github stars
  - star history
  - llm frameworks
  - repository health
title: Does LangChain or LlamaIndex have more GitHub stars right now?
---

**`langchain-ai/langchain` leads the LangChain vs LlamaIndex GitHub stars comparison with 151,335 stars, while `run-llama/llama_index` has 53,425, according to [CountDeck's live star race](https://countdeck.app/race/langchain-vs-llamaindex) on December 29, 2026. The gap is 97,910 stars, and LangChain is gaining them faster.** A star count measures attention to a repository and doesn't show which framework fits your job.

> **Key Takeaways**
> - Calendar date shows which repository gained stars in the same month. Days since first star compares both at the same age.
> - LangGraph lives in [`langchain-ai/langgraph`](https://github.com/langchain-ai/langgraph), so its stars sit outside the `langchain-ai/langchain` count.
> - Stars record what the crowd did. Commits record what the maintainers did, so check them separately before adding a dependency.
> - Package downloads are a separate signal, and one developer or build server can download the same package repeatedly.

## LangChain vs LlamaIndex GitHub stars: which repository has more?

`langchain-ai/langchain` has more stars than `run-llama/llama_index`: 151,335 against 53,425 on December 29, 2026, according to [CountDeck's LangChain and LlamaIndex star race](https://countdeck.app/race/langchain-vs-llamaindex). Dividing the larger count by the smaller gives a ratio of about 2.83 to 1.

![Illustration for LangChain vs LlamaIndex GitHub stars: which repository has more?](https://api.birchseek.com/m/tLgXvw-WTKezRbAaaseBRaJoqLn7Lhsf.webp)

| Criterion | LangChain | LlamaIndex |
| --- | --- | --- |
| Exact slug | `langchain-ai/langchain` | `run-llama/llama_index` |
| Stars on December 29, 2026 | 151,335 | 53,425 |
| Stars gained per day, 30-day pace | about 39.5 | about 12.1 |
| Main job | Agent orchestration | Data-heavy LLM apps |

Subtract two counts only when they share a reading date. If you read LlamaIndex today and LangChain 7 days later, the later total includes a week of extra stars. At CountDeck's pace, that delay alone would add about 277 stars to the gap.

To refresh the LangChain vs LlamaIndex GitHub stars numbers, read both totals in one sitting:

1. Open [the LangChain repository](https://github.com/langchain-ai/langchain) and [the LlamaIndex repository](https://github.com/run-llama/llama_index), then note each star total.
2. For unrounded numbers, request both API records and read `stargazers_count`. The `created_at` field in the same record gives the repository's creation date.
3. Write the date beside both counts before you calculate the gap.

```bash
curl https://api.github.com/repos/langchain-ai/langchain
curl https://api.github.com/repos/run-llama/llama_index
```

For an earlier date, set the same end date for both repositories in [gitdebt's star history comparison](https://gitdebt.com/compare).

The star leader may still be the wrong tool for your job. [LangChain's own comparison page](https://www.langchain.com/resources/langchain-vs-llamaindex) separates the two by workload:

- LangChain is best for orchestration-heavy agents that need branching, loops, retries and approvals.
- LlamaIndex is best for data-heavy LLM applications that need file parsing, hybrid search and recursive retrieval.

## How has the LangChain vs LlamaIndex GitHub stars gap grown over time?

`langchain-ai/langchain` is gaining stars faster than `run-llama/llama_index`: about 39.5 a day against 12.1 at the 30-day pace, according to [CountDeck's reading on December 29, 2026](https://countdeck.app/race/langchain-vs-llamaindex). That pace describes one window and can change.

To see how each total accumulated before that window, chart both star histories. gitdebt shows star history for public repositories [with no sign-in](https://gitdebt.com/blog/github-repository-analytics-free).

1. Open [the comparison chart on gitdebt](https://gitdebt.com/compare) and add `langchain-ai/langchain` and `run-llama/llama_index`. You'll see two lines on one set of axes. Copy the full slugs, because a fork or a similarly named repository has its own stars. Note the source and coverage date on the chart.

2. Read the chart by calendar date. Pick one period and compare how far each line climbs between its start and end. The steeper line on a linear scale gained more stars in those months.

3. Switch to days since first star. Both lines now start at day zero, so any point on the horizontal axis compares the repositories at equal age. Stop at the last day the younger repository has reached. The guide to [comparing GitHub stars over time](https://gitdebt.com/blog/github-stars-compare) covers windows and alignment.

4. Switch between linear and log scale, then export the star history as CSV or JSON. The file holds dated values you can check or plot again.

A linear scale shows the absolute gap: equal vertical distances mean equal numbers of stars. A log scale shows proportional growth, so a repository going from 1,000 to 2,000 stars climbs as far as one going from 10,000 to 20,000. That suits two repositories of unequal size.

To reuse a single repository's chart, embed it as a plain image URL: `https://api.gitdebt.com/api/repos/OWNER/REPO/chart.svg`. Replace `OWNER/REPO` with either slug. You can also [chart any repository's star history](https://gitdebt.com/) to add context from another project you're considering.

## What does the LangChain vs LlamaIndex GitHub stars gap leave out?

The star gap leaves out production use, code quality and fit for a task, because it shows only that more GitHub accounts currently star one repository than the other. It can't explain why people starred either one.

GitHub says [starring a repository](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) makes it easy to find again later and shows appreciation to the maintainer for their work. Someone can do both without installing the package. For a way to read that signal beside commits, see [whether GitHub stars are meaningless for picking a dependency](https://gitdebt.com/blog/github-stars-meaningless).

The two projects also describe different scopes. The [LangChain README](https://github.com/langchain-ai/langchain) describes "a framework for building agents and LLM-powered applications." An LLM is a large language model, the kind of system behind a chatbot.

The [LlamaIndex README](https://github.com/run-llama/llama_index) calls its project a "data framework" and lists connectors for sources such as APIs, PDFs and SQL. Those scopes can attract different audiences, which is context for the gap and isn't a proven cause.

LangGraph shows where one repository's count stops. Its [README](https://github.com/langchain-ai/langgraph) describes a "low-level orchestration framework," meaning code that controls the order of an agent's steps. [LangChain's documentation](https://docs.langchain.com/oss/python/langchain/overview) says LangChain agents are built on top of LangGraph, yet LangGraph has its own repository and star count.

If you star `langchain-ai/langgraph`, the total on `langchain-ai/langchain` stays the same. Star both, and each repository counts you once. Adding the two totals would then count your account twice, so the sum can't tell you how many people follow the wider project.

## Which framework fits agents, and which fits document retrieval?

LangChain and LlamaIndex both cover agents and document retrieval, so choose by the job you're starting with and the documentation that matches it.

1. Agents and orchestration: LangChain's documentation says its agents [are built on top of LangGraph](https://docs.langchain.com/oss/python/langchain/overview), which supplies durable execution, streaming and persistence. LlamaIndex describes a workflow as [an event-driven, step-based way](https://developers.llamaindex.ai/python/framework/module_guides/workflow/) to control how an application runs.

2. For LlamaIndex, start with the pages on data connectors and indexes, the base for RAG (retrieval-augmented generation).

3. Work that needs both: LlamaIndex's [starter tutorial](https://developers.llamaindex.ai/python/framework/getting_started/starter_example/) builds a basic agent, then adds RAG capabilities. In LangChain, start with a small RAG agent.

To choose between them, build one small version of your task in each framework. Use the same documents, questions and model, then compare the answers and the code you'd have to maintain.

## How do you check the health of both repositories before you depend on one?

You check the health of both repositories by reading what their commits show in two gitdebt reports, then comparing package downloads with stars on the head-to-head page. [gitdebt measures its four health readings from commits](https://gitdebt.com/), so they can disagree with the star history.

1. Open `gitdebt.com/langchain-ai/langchain` and `gitdebt.com/run-llama/llama_index` in separate tabs. Check each owner and repository name, because a fork or sibling project has its own history.
2. Compare maintenance first. Look for recent commit activity in both reports, and remember that a busy history doesn't measure code quality. For a closer look, [check whether a GitHub repo is maintained](https://gitdebt.com/blog/check-github-repo-maintained).
3. Read ownership next, and check whether one or two people write most of the commits.
4. Compare repair load, then open several fix-labelled commits. The reading depends on how each team words its commit messages, so a high share doesn't prove bugs.
5. Check debt markers for `TODO` and `FIXME` movement. They miss any debt that nobody marked in a comment.
6. Open `gitdebt.com/vs/langchain-ai/langchain/run-llama/llama_index` and read downloads beside stars. Match the package name and time window before you [compare GitHub stars with downloads](https://gitdebt.com/blog/github-stars-vs-downloads).

Download totals don't count unique users. npm says its totals include [automated build servers](https://blog.npmjs.org/post/92574016600/numeric-precision-matters-how-npm-download-counts-work), so CI and repeat installs can raise them. For Python packages, the Python Packaging User Guide says [mirrors can raise or lower download counts](https://packaging.python.org/en/latest/guides/analyzing-pypi-package-downloads/).

Keep a dated note for each repository: four health readings, one download window and any commits you want to inspect. Treat every reading as a directional signal. If two signals disagree, open the recent commits and releases before you add the dependency.

## Frequently asked questions

### Can I use LlamaIndex with LangChain in the same project?

Yes, the two frameworks work together in one project. For example, a LangChain agent can query data you've indexed in LlamaIndex.

### When will LlamaIndex pass LangChain in GitHub stars?

LlamaIndex won't pass LangChain while both keep their recent pace, because LangChain has the higher count and is gaining stars faster. Compare the stars each gained over the same window, then repeat the reading with a later window.

### Can a repository's star count go down?

A repository's star count goes down when people remove their stars. GitHub's documentation describes [how to unstar a repository](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) you previously starred. You can [date a drop in GitHub stars](https://gitdebt.com/blog/github-stars-drop) from the star history.

## Chart both star histories, then read the commits

Choose the framework that fits your job, then look up its repository on gitdebt: `langchain-ai/langchain` or `run-llama/llama_index`. Read the star history first and note the months when its slope changes.

Then check the commits for a drop in those same months.

Before a major upgrade, open the same report and compare it with your dated note.

[Chart any repository's star history](https://gitdebt.com/) to start. gitdebt is [free for public repositories and works signed out](https://gitdebt.com/blog/github-repository-analytics-free).

## Sources

[CountDeck's live star race](https://countdeck.app/race/langchain-vs-llamaindex) · [langchain-ai/langgraph (GitHub)](https://github.com/langchain-ai/langgraph) · [LangChain vs LlamaIndex: from retrieval to reliable AI…](https://www.langchain.com/resources/langchain-vs-llamaindex) · [GitHub repository analytics free: Stars vs commit history](https://gitdebt.com/blog/github-repository-analytics-free) · [Compare GitHub star history](https://gitdebt.com/compare) · [Saving repositories with stars - GitHub Docs](https://docs.github.com/en/get-started/exploring-projects-on-github/saving-repositories-with-stars) · [run-llama/llama_index README](https://github.com/run-llama/llama_index) · [LangChain overview - Docs by LangChain](https://docs.langchain.com/oss/python/langchain/overview). Every other source is linked where the article cites it.

Facts checked on 29 December 2026 against 14 sources.
