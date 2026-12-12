---
id: c54b4d1f-f711-5c55-b96c-297a9e4122d9
type: semantic
created: "2026-05-27T09:00:00Z"
modified: "2026-06-03T09:00:00Z"
namespace: _semantic/constraints
title: Seasonal timetable notice
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Seasonal timetable notice
  entity_type: constraint
  entity_id: C-006
  statements:
    - "When the seasonal timetable changes, the operator shall publish the change at least twenty-eight days before it takes effect."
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
    - C-008
---

# Seasonal timetable notice

When the seasonal timetable changes, the operator shall publish the change at least twenty-eight days before it takes effect.

Authority: Invented route concession, clause 9
