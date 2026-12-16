# AI and Automation

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects using AI features or autonomous agents
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines requirements for AI-assisted features and autonomous
agents, including the use of AI development tools such as Trae.

## 2. Data protection

- Personal data MUST NOT be sent to external AI services without a lawful basis
  and an explicit decision (see
  [Compliance and Legal](../standards/compliance-and-legal.md)).
- Data sent to AI services MUST be minimized.
- Sensitive data (secrets, credentials, personal data) MUST NOT be included in
  prompts to external models.

## 3. Permissions

- AI features MUST operate with least privilege.
- An AI agent MUST NOT have broader permissions than required for its task.
- Privileged actions MUST require explicit authorization.

## 4. Tool permissions

- Tools available to an agent MUST be explicitly defined and limited.
- Destructive tools (delete, deploy, write to production) MUST require explicit
  confirmation or MUST be disabled by default.
- Tool use MUST be logged for auditability.

## 5. Validation of AI output

- AI output MUST be treated as untrusted input.
- AI-generated code MUST be reviewed, tested and validated before use.
- AI-generated content MUST NOT be published or executed without validation.

## 6. Human oversight

- A human MUST remain accountable for AI-assisted decisions.
- High-impact actions MUST require human approval.
- Fully autonomous operation MUST NOT be enabled for security- or
  data-critical actions.

## 7. Sandbox isolation

- Autonomous agents SHOULD run in an isolated environment.
- Execution of untrusted or generated code MUST occur in a sandbox.
- Sandbox escape protections MUST be considered.

## 8. Auditability

- AI-driven actions that affect systems or data MUST be logged.
- Logs MUST record what was done, by which agent or tool, and when.
- Audit records MUST NOT contain secrets.

## 9. Cost management

- AI usage costs MUST be monitored where usage is billed.
- Limits and budgets SHOULD be defined.
- Cost anomalies MUST be detectable.

## 10. Resource management

- AI features MUST NOT consume unbounded resources.
- Timeouts and limits MUST be defined.
- Runaway loops and unbounded retries MUST be prevented.

## 11. External models and APIs

- External AI providers MUST be evaluated for security, privacy and reliability.
- Data flows to external providers MUST be documented.
- Provider outages MUST be handled gracefully.

## 12. Prompt injection protection

- Prompts and their inputs MUST be treated as untrusted.
- Untrusted content MUST NOT be able to override system instructions or tool
  permissions.
- Outputs that trigger actions MUST be validated independently.

## 13. Handling untrusted input

- Untrusted input MUST be validated before it reaches an AI model or an agent.
- Untrusted input MUST NOT be able to escalate privileges or reach unintended
  tools.
