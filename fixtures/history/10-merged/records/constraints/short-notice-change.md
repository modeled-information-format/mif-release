---
id: 17d1bd49-b17a-5af2-9686-35f571b69f43
type: semantic
created: "2026-05-27T09:00:00Z"
modified: "2026-06-03T09:00:00Z"
namespace: _semantic/constraints
title: Short-notice timetable change
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Short-notice timetable change
  entity_type: constraint
  entity_id: C-007
  statements:
    - "If a crossing is withdrawn with less than fourteen days of notice, then the operator shall notify every ticket holder for that crossing."
  constraint_type: contractual
  hardness: firm
  status: superseded
  scope:
    - VO.1
  authority: "Invented route concession, clause 10"
  exception_path: Written consent of the harbour board.
  verification:
    - withdrawal log review
  successors:
    - C-008
---

# Short-notice timetable change

If a crossing is withdrawn with less than fourteen days of notice, then the operator shall notify every ticket holder for that crossing.

Authority: Invented route concession, clause 10
