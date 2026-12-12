---
id: 9e7fe7ce-90ac-5cec-a8be-8ee5c6b375f8
type: semantic
created: "2026-03-09T09:00:00Z"
modified: "2026-03-16T09:00:00Z"
namespace: _semantic/constraints
title: Fog signal interval
tags:
  - constraint
ontology:
  id: enterprise-architecture
  version: "0.4.0"
entity:
  name: Fog signal interval
  entity_type: constraint
  entity_id: C-005
  statements:
    - "While visibility is below two hundred metres, the harbour signal shall sound at intervals of no more than two minutes."
  constraint_type: technical-platform
  hardness: firm
  status: retired
  scope:
    - HM.2
  authority: Invented harbour bylaw 31
  exception_path: "Harbour master's direction."
  verification:
    - signal log review
---

# Fog signal interval

While visibility is below two hundred metres, the harbour signal shall sound at intervals of no more than two minutes.

Authority: Invented harbour bylaw 31
