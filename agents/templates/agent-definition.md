# Agent Definition Template

> **Status:** Template
> **Scope:** Use for every new agent definition
> **Source:** EpycSolutions Group Agent Governance Standard

Copy this template when defining a new agent. Replace the placeholder values with
real data. An incomplete definition MUST NOT be used for an active agent.

## Agent name

_The unique display name of the agent._

## Agent ID

_A stable, unique identifier._

## Version

_The version of this agent definition._

## Role

_The role from [ROLE_DEFINITIONS.md](../ROLE_DEFINITIONS.md) that this agent
performs._

## Purpose

_Why this agent exists and what it is responsible for._

## Responsibilities

- _Responsibility 1_
- _Responsibility 2_

## Allowed actions

- _Action 1_
- _Action 2_

## Restricted actions

- _Restricted action 1_
- _Restricted action 2_

## Permission level

_The assigned level from [PERMISSIONS.md](../PERMISSIONS.md) (0-4)._

## Accessible resources

- _Repository, environment, service, or data scope 1_
- _Repository, environment, service, or data scope 2_

## Allowed tools

- _Tool 1_
- _Tool 2_

## Data access

_The data classes the agent may access, per
[DATA_HANDLING.md](../DATA_HANDLING.md)._

## Human oversight

_The responsible human owner and the required control points._

## Approval requirements

_The actions that require approval, per [APPROVALS.md](../APPROVALS.md)._

## Expected outputs

- _Output 1_
- _Output 2_

## Failure handling

_How the agent behaves on errors and blockers, per
[ERROR_HANDLING.md](../ERROR_HANDLING.md)._
