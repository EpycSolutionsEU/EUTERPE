# Frontend and UX

> **Status:** Binding
> **Scope:** All EpycSolutions Group projects with a user interface
> **Source:** EpycSolutions Group Development Standard

## 1. Purpose

This standard defines a group-wide quality standard for user interfaces. Products
MAY have their own visual identity. A common quality standard does **not** mean
that all products must look the same.

## 2. Interaction principles

- Interaction MUST be consistent within a product.
- Every action MUST provide immediate and understandable feedback.
- Destructive actions MUST require confirmation where data loss is possible.
- The interface MUST never leave the user without a way to continue or recover.

## 3. Information architecture

- Information MUST be structured so users can find what they need with minimal
  effort.
- Hierarchy and grouping MUST be meaningful and consistent.
- Labels and terms MUST be used consistently across the product.

## 4. Navigation

- Navigation MUST be predictable and consistent.
- The user's current location MUST be identifiable.
- Deep links SHOULD be supported where the platform allows.

## 5. Responsive design

- Layouts MUST adapt to the supported viewport sizes and devices.
- Content MUST remain usable and readable at every supported size.
- Touch targets MUST be large enough for touch interaction.

## 6. Accessibility

- Interfaces MUST target WCAG 2.2 level AA unless a project documents a stricter
  goal.
- Color MUST NOT be the only means of conveying information.
- Sufficient contrast MUST be ensured for text and interactive elements.
- Images and non-text content MUST have text alternatives where meaningful.

## 7. Keyboard operation

- All interactive elements MUST be reachable and operable by keyboard.
- Focus order MUST be logical.
- Focus state MUST be clearly visible.
- Keyboard shortcuts MUST NOT conflict with assistive technology.

## 8. States

Every data-driven or asynchronous view MUST define and implement:

- **Loading state** - the interface communicates that work is in progress.
- **Empty state** - the interface explains that there is no data and how to add
  some.
- **Error state** - the interface explains what went wrong and how to recover.
- **Success state** - the interface confirms that an action succeeded.

Partially loaded or undefined states MUST NOT be left unhandled.

## 9. Forms and validation

- Every input MUST have a visible, associated label.
- Validation MUST occur at the appropriate time and MUST give specific, actionable
  messages.
- Error messages MUST be associated with the field they relate to.
- Required and optional fields MUST be clearly distinguishable.

## 10. Notifications, dialogs and confirmations

- Notifications MUST be used for transient, non-blocking feedback.
- Dialogs MUST be used where user attention is required.
- Dialogs MUST be dismissible and MUST manage focus correctly.
- Information MUST NOT be communicated by color alone.

## 11. Design tokens

- Colors, spacing, typography, radii and shadows MUST be defined as design tokens,
  not hard coded in components.
- Tokens MUST be the single source of truth for visual values.
- Token names MUST be stable and semantic.

## 12. Component architecture

- Reusable interface elements MUST be implemented as components with explicit
  contracts.
- Components MUST be documented with their properties and states.
- Duplicate implementations of the same element MUST be avoided.
- Components MUST support the states defined in section 8.

## 13. Typography, spacing and layout

- Typography MUST use a defined scale.
- Spacing MUST follow a consistent scale.
- Layout MUST use a consistent grid or spacing system.

## 14. Dark and light mode

- Where a product offers dark and light mode, both MUST meet the accessibility
  requirements in section 6.
- The mode MUST respect the user's preference where the platform provides one.

## 15. Internationalization

All user-facing text MUST follow
[Internationalization](internationalization.md). Hard coded text is prohibited.
