---
id: 70bb9b0e-095f-53b8-befc-6769dfe7bcf9
type: semantic
created: "2026-03-09T09:00:00Z"
modified: "2026-05-27T09:00:00Z"
namespace: _semantic/constraints
title: Timetable publication lead time
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Timetable publication lead time
  entity_type: constraint
  entity_id: C-002
  statements:
    - "When a timetable changes, the operator shall publish the change at least fourteen days before it takes effect."
  constraint_type: contractual
  hardness: firm
  status: superseded
  scope:
    - VO.1
  authority: "Invented route concession, clause 9"
  exception_path: Written consent of the harbour board.
  verification:
    - timetable release check
  successors:
    - C-006
    - C-007
---

# Timetable publication lead time

When a timetable changes, the operator shall publish the change at least fourteen days before it takes effect.

Authority: Invented route concession, clause 9
