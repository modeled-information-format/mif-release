---
id: 64a5548b-7f07-50bc-9878-81a825b97b9e
type: semantic
created: "2026-03-09T09:00:00Z"
modified: "2026-06-10T09:00:00Z"
namespace: _semantic/constraints
title: Crew rest between duties
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Crew rest between duties
  entity_type: constraint
  entity_id: C-001
  statements:
    - The roster shall give each crew member at least eleven hours of rest between duties.
  constraint_type: regulatory
  hardness: firm
  status: retired
  scope:
    - VO.2
  authority: "Invented Harbour Safety Order, article 4"
  exception_path: None; the order allows no exception.
  verification:
    - roster review
---

# Crew rest between duties

The roster shall give each crew member at least eleven hours of rest between duties.

Authority: Invented Harbour Safety Order, article 4
