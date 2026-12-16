# Agent Governance

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects and every AI agent acting on them
> **Source:** EpycSolutions Group Agent Governance Standard

## 1. Purpose

This document defines the governance architecture for all AI agents in an
EpycSolutions Group project: the principles, the binding hierarchy, the agent
types covered, and the rules for multi-agent cooperation. Detailed rules live in
the specialized documents referenced throughout.

## 2. Scope of agent types

This standard MUST apply to at least the following agent types:

- Coding Agents
- Development Agents
- Code Review Agents
- Testing Agents
- Documentation Agents
- Research Agents
- Security Agents
- Infrastructure Agents
- DevOps Agents
- Database Agents
- Automation Agents
- Support Agents
- General Purpose Agents
- Autonomous and orchestrated multi-agent systems

## 3. System independence

- This standard MUST work independently of the concrete agent system in use.
- It MUST be applicable to, for example, Trae, OpenHands, OpenCode, Claude Code,
  other coding agents, self-developed agent systems, and local or external AI
  models.
- No agent system MAY be treated as trusted or privileged merely because of its
  product name or origin.
- Trust MUST be derived from assigned permissions
  ([PERMISSIONS.md](PERMISSIONS.md)) and verified behavior, not from brand.

## 4. Governing principles

The following principles are binding:

| # | Principle | Meaning |
| --- | --- | --- |
| 1 | Human Accountability | Responsibility for agent systems remains with the responsible humans. |
| 2 | Controlled Autonomy | Autonomy is allowed but bounded by defined permissions. |
| 3 | Least Privilege | Agents receive only the permissions their task requires. |
| 4 | Transparency | Agent activity MUST be traceable. |
| 5 | Security by Design | Security is considered at design time. |
| 6 | Privacy by Design | Personal and confidential data MUST be protected. |
| 7 | Explicit Authorization | Critical actions require explicit approval. |
| 8 | Reversibility | Changes SHOULD be reversible where possible. |
| 9 | Accountability | Responsibilities MUST be assigned unambiguously. |
| 10 | Continuous Evaluation | Agents and their results MUST be reviewed regularly. |

NEITHER a blanket rejection of autonomous agents NOR an uncontrolled release of
all agent actions is acceptable under this standard.

## 5. Rule hierarchy

Agent rules exist at four levels:

| Level | Name | Home |
| --- | --- | --- |
| 1 | Group-wide Agent Rules | This standard (`AGENTS.md` and `agents/`). |
| 2 | Project-specific Agent Rules | The project's agent rules. |
| 3 | Agent-specific Instructions | A role or agent definition. |
| 4 | Task-specific Permissions | The permissions for one task. |

- A lower level MUST NOT weaken a higher level.
- A conflict MUST be resolved in favour of the higher level.
- Lower levels MAY add stricter or more specific requirements.
- Security, permission and human-oversight requirements MUST NOT be weakened at
  any level.

## 6. Accountability and responsibility

- Every agent action MUST have a responsible human owner.
- The owner is the person or role that assigned the task and granted the
  permissions.
- An agent MUST NOT be presented as the accountable party for an outcome.
- Responsibilities MUST be recorded as part of the task
  ([TASK_LIFECYCLE.md](TASK_LIFECYCLE.md)).

## 7. Roles

- Standardized roles are defined in [ROLE_DEFINITIONS.md](ROLE_DEFINITIONS.md)
  and in the [roles/](roles) directory.
- An agent MUST NOT take on all roles merely because it is technically capable
  of doing so.
- Combining roles (for example developing and reviewing the same change) MUST be
  avoided where it removes independent review.

## 8. Multi-agent governance

When more than one agent works on a project:

- Agents MAY work in parallel only if their tasks and changes are sufficiently
  separated.
- The following MUST be prevented:
  - uncontrolled concurrent changes to the same files;
  - agents overwriting each other's changes;
  - infinite loops between agents;
  - uncontrolled task delegation;
  - unbounded agent chains;
  - redundant repetition of the same work.
- An orchestrator (see [roles/orchestrator.md](roles/orchestrator.md)) MUST be
  able to determine at any time:
  - which agents are active;
  - which tasks are assigned;
  - which permissions are in effect;
  - which changes have been made;
  - which tasks are complete;
  - which approvals are still missing.
- Shared context and shared files MUST be coordinated through a single owner
  per resource.
- Delegation MUST be bounded: an agent MUST NOT create unbounded sub-agent
  chains.
- Results produced by one agent and used by another MUST be validated by the
  consuming agent.

## 9. Continuous evaluation

- Agent behavior and results MUST be reviewed regularly.
- Repeated errors, permission violations or unreviewed assumptions MUST trigger
  a review and, where necessary, a permission reduction.
- Permission levels MUST NOT be raised automatically as a reward for a
  successful task (see [PERMISSIONS.md](PERMISSIONS.md)).

## 10. Quality self-verification

This standard MUST remain:

| Check | Expectation |
| --- | --- |
| Roles unambiguous? | Yes - defined once in [ROLE_DEFINITIONS.md](ROLE_DEFINITIONS.md) and the role files. |
| Permissions clearly defined? | Yes - [PERMISSIONS.md](PERMISSIONS.md) defines levels 0-4. |
| Autonomous actions regulated? | Yes - [AUTONOMY.md](AUTONOMY.md). |
| Human approvals unambiguous? | Yes - [APPROVALS.md](APPROVALS.md) and [HUMAN_OVERSIGHT.md](HUMAN_OVERSIGHT.md). |
| Sensitive data handled? | Yes - [DATA_HANDLING.md](DATA_HANDLING.md) and [PRIVACY.md](PRIVACY.md). |
| Prompt injection covered? | Yes - [SECURITY.md](SECURITY.md). |
| Multi-agent cooperation covered? | Yes - section 8 of this document. |
| Tool permissions traceable? | Yes - [TOOL_USAGE.md](TOOL_USAGE.md). |
| Task lifecycle and reporting complete? | Yes - [TASK_LIFECYCLE.md](TASK_LIFECYCLE.md) and [COMMUNICATION.md](COMMUNICATION.md). |
| Security incidents regulated? | Yes - [INCIDENT_RESPONSE.md](INCIDENT_RESPONSE.md). |
| Documents free of contradictions? | Yes - rules have a single home and reference each other. |
| Understandable by different agent systems? | Yes - explicit loading instructions in [`../AGENTS.md`](../AGENTS.md). |
| Works without project-specific prior knowledge? | Yes - rules are self-contained and project rules are additive. |
