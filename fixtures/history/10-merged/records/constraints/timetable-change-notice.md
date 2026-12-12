---
id: ba1117ed-ebc3-5f3b-916d-49e7d767dbd7
type: semantic
created: "2026-06-03T09:00:00Z"
modified: "2026-06-03T09:00:00Z"
namespace: _semantic/constraints
title: Timetable change notice
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Timetable change notice
  entity_type: constraint
  entity_id: C-008
  statements:
    - "When a timetable changes, the operator shall publish the change at least twenty-eight days before it takes effect."
    - "If a crossing is withdrawn with less notice, then the operator shall notify every ticket holder for that crossing."
  constraint_type: contractual
  hardness: firm
  status: active
  scope:
    - VO.1
  authority: "Invented route concession, clauses 9 and 10"
  exception_path: Written consent of the harbour board.
  verification:
    - timetable release check
    - withdrawal log review
---

# Timetable change notice

When a timetable changes, the operator shall publish the change at least twenty-eight days before it takes effect.

If a crossing is withdrawn with less notice, then the operator shall notify every ticket holder for that crossing.

Authority: Invented route concession, clauses 9 and 10
