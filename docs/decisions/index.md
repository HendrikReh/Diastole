# Decision index

[Modernization plan](../modernization.md) · [Architecture records](README.md)

Each row names the primary issue or epic. Its dependencies and current status live in Beads. Record links explain the nearest architectural decision. Product scope, versioning and ownership are in the plan.

## Direction

| Question | Agreed direction | Record | Beads |
| --- | --- | --- | --- |
| Q1 | Maintain a publicly distributable game over multiple releases | [10](10.md) | Xenon2-4n9 |
| Q2 | Retain one Rust crate, Bevy and the generators | [01](01.md) | Xenon2-4n9.4 |
| Q3 | Prioritize flight and save correctness | [04](04.md) | Xenon2-4n9.2 |
| Q4 | Make new content extensible | [06](06.md) | Xenon2-4n9.7 |
| Q5 | Prioritize sustained phone play and preserve Mac quality | [08](08.md) | Xenon2-4n9.9 |
| Q6 | Protect local data without online enforcement | [07](07.md) | Xenon2-4n9.8 |
| Q7 | Use local quality gates | [10](10.md) | Xenon2-4n9.12.4 |
| Q8 | Separate engineering references from agent instructions | [10](10.md) | Xenon2-4n9.11 |

## Boundaries and standards

| Question | Agreed direction | Record | Beads |
| --- | --- | --- | --- |
| Q9 | Run gameplay without a renderer | [01](01.md) | Xenon2-4n9.4.2 |
| Q10 | Reproduce one build on one platform | [02](02.md) | Xenon2-4n9.5.3 |
| Q11 | Evaluate fixed ticks and interpolation | [03](03.md) | Xenon2-4n9.5.4 |
| Q12 | Separate flight and player states | [04](04.md) | Xenon2-4n9.3.1 |
| Q13 | Encapsulate consequential mutations | [04](04.md) | Xenon2-4n9.3 |
| Q14 | Combine typed definitions, text levels and Rust behaviour | [06](06.md) | Xenon2-4n9.7.2 |
| Q15 | Keep permanent content identities | [06](06.md) | Xenon2-4n9.7.1 |
| Q16 | Extract boss behaviour by family | [05](05.md) | Xenon2-4n9.6.2 |
| Q17 | Share hit resolution across weapons | [05](05.md) | Xenon2-4n9.6.1 |
| Q18 | Exclude mods and executable third-party content | [06](06.md) | Xenon2-4n9.7 |
| Q19 | Distinguish proven budgets from feasibility goals | [08](08.md) | Xenon2-4n9.1.3 |
| Q20 | Release redundant copies before testing streaming | [08](08.md) | Xenon2-4n9.9.4 |
| Q21 | Centralize rendering policy | [08](08.md) | Xenon2-4n9.9.3 |
| Q22 | Compare controlled variants and retain unsuccessful experiments | [08](08.md) | Xenon2-4n9.1.2 |
| Q23 | Share storage safeguards across separate files | [07](07.md) | Xenon2-4n9.8 |
| Q24 | Preserve every released player format | [07](07.md) | Xenon2-4n9.8.2 |
| Q25 | Revoke assisted-flight eligibility permanently | [04](04.md) | Xenon2-4n9.3.2 |
| Q26 | Isolate native and unsafe operations | [09](09.md) | Xenon2-4n9.10.1 |
| Q27 | Test whole scenarios across screens | [01](01.md) | Xenon2-4n9.1 |
| Q28 | Provide local recipes and isolated equivalents | [10](10.md) | Xenon2-4n9.12.4 |
| Q29 | Organize project documentation by subject | [10](10.md) | Xenon2-4n9.11 |
| Q30 | Deliver small playable increments | [10](10.md) | Xenon2-4n9 |

## Migration

| Question | Agreed direction | Record | Beads |
| --- | --- | --- | --- |
| Q31 | Check dependency boundaries | [01](01.md) | Xenon2-4n9.4.1 |
| Q32 | Make visuals optional on gameplay entities | [01](01.md) | Xenon2-4n9.4.2 |
| Q33 | Separate commands, durable state and notifications | [04](04.md) | Xenon2-4n9.4.1 |
| Q34 | Name simulation phases and order conflicting work | [01](01.md) | Xenon2-4n9.4.1 |
| Q35 | Compose smaller owners within Run | [04](04.md) | Xenon2-4n9.3 |
| Q36 | Separate seeded random streams | [02](02.md) | Xenon2-4n9.5.2 |
| Q37 | Resolve outcome-sensitive ties deterministically | [02](02.md) | Xenon2-4n9.5.2 |
| Q38 | Normalize player, autopilot and playback input | [02](02.md) | Xenon2-4n9.5.1 |
| Q39 | Preserve both clocks and variable game speed | [03](03.md) | Xenon2-4n9.5.4 |
| Q40 | Bound recovery from delayed frames | [03](03.md) | Xenon2-4n9.5.4 |
| Q41 | Keep replay internal | [02](02.md) | Xenon2-4n9.5.3 |
| Q42 | Credit simultaneous boss defeats and final victory | [04](04.md) | Xenon2-4n9.3.1 |
| Q43 | Freeze gameplay during suspension | [04](04.md) | Xenon2-4n9.3.1 |
| Q44 | Preserve tactical purchases through Equip | [04](04.md) | Xenon2-4n9.3.3 |
| Q45 | Make successful hits legible | [05](05.md) | Xenon2-4n9.6.1 |
| Q46 | Preserve mixed speeds and score at earning time | [04](04.md) | Xenon2-4n9.3.2 |
| Q47 | Keep the direct terminal victory | [04](04.md) | Xenon2-4n9.11.1 |
| Q48 | Use readable settings and versioned structured records | [07](07.md) | Xenon2-4n9.8.3 |
| Q49 | Replace files safely and retain a good backup | [07](07.md) | Xenon2-4n9.8.1 |
| Q50 | Recover valid data and disclose meaningful failures | [07](07.md) | Xenon2-4n9.8.3 |
| Q51 | Preserve ambiguous world attribution | [07](07.md) | Xenon2-4n9.8.2 |
| Q52 | Defer saving unfinished flights | [07](07.md) | Xenon2-4n9.8 |
| Q53 | Exercise properties with generated sequences | [10](10.md) | Xenon2-4n9.1.4 |
| Q54 | Test complete campaigns and recorded scenarios | [01](01.md) | Xenon2-4n9.1.5 |
| Q55 | Compare controlled pictures with human review | [08](08.md) | Xenon2-4n9.1.6 |
| Q56 | Investigate regressions against measurement noise | [08](08.md) | Xenon2-4n9.1.3 |
| Q57 | Separate fast, comprehensive and release tiers | [10](10.md) | Xenon2-4n9.12.4 |
| Q58 | Sequence migration by evidence and dependency | [10](10.md) | Xenon2-4n9 |
| Q59 | Track work through Beads epics and child issues | [10](10.md) | Xenon2-4n9 |
| Q60 | Keep changes independently reviewable | [10](10.md) | Xenon2-4n9 |
| Q61 | Preserve gameplay, art, sound and narrative | [05](05.md) | Xenon2-4n9.1.1 |
| Q62 | Record decisions and reconsideration conditions | [10](10.md) | Xenon2-4n9.11 |
| Q63 | Require applicable evidence before closure | [10](10.md) | Xenon2-4n9.12.6 |

## Quality and execution

| Question | Agreed direction | Record | Beads |
| --- | --- | --- | --- |
| Q64 | Classify intentional, defective and ambiguous behaviour | [04](04.md) | Xenon2-4n9.1.1 |
| Q65 | Compare difficulty distributions across seeds | [02](02.md) | Xenon2-4n9.1.5 |
| Q66 | Use identical gameplay rules across devices | [01](01.md) | Xenon2-4n9.5.1 |
| Q67 | Measure input latency | [03](03.md) | Xenon2-4n9.1.3 |
| Q68 | Preserve wide gameplay boundaries across displays | [09](09.md) | Xenon2-4n9.10.2 |
| Q69 | Treat M1 with 8 GB as a candidate minimum | [09](09.md) | Xenon2-4n9.10.2 |
| Q70 | Verify declared operating-system floors | [09](09.md) | Xenon2-4n9.10.2 |
| Q71 | Use iPhone 14 as the reference and test older devices | [09](09.md) | Xenon2-4n9.10.2 |
| Q72 | Prioritize iPhone for mobile distribution and defer iPad | [09](09.md) | Xenon2-8ro.5 |
| Q73 | Keep other platforms outside scope | [09](09.md) | Xenon2-4n9.10 |
| Q74 | Protect information before visual detail | [08](08.md) | Xenon2-4n9.9.3 |
| Q75 | Evaluate battery saving separately | [08](08.md) | Xenon2-4n9.9.5 |
| Q76 | Separate cool, sustained and unplugged trials | [08](08.md) | Xenon2-4n9.1.3 |
| Q77 | Reclaim optional data under pressure | [08](08.md) | Xenon2-4n9.9.4 |
| Q78 | Measure startup and transitions | [08](08.md) | Xenon2-4n9.1.3 |
| Q79 | Calibrate per-content budgets | [08](08.md) | Xenon2-4n9.1.3 |
| Q80 | Require evidence for specialized optimizations | [08](08.md) | Xenon2-4n9.9 |
| Q81 | Reduce intensity without changing eligibility | [08](08.md) | Xenon2-8ro.9 |
| Q82 | Provide non-colour cues | [08](08.md) | Xenon2-4n9.10.4 |
| Q83 | Scale menus and hit targets | [09](09.md) | Xenon2-8ro.11 |
| Q84 | Require touch action parity | [09](09.md) | Xenon2-4n9.10.3 |
| Q85 | Allow initial launch without phone controller support | [09](09.md) | Xenon2-8ro.10 |
| Q86 | Make important audio cues visible | [08](08.md) | Xenon2-4n9.10.4 |
| Q87 | Retain explicit offline constraints | [10](10.md) | Xenon2-4n9.12.3 |
| Q88 | Offer inspectable local diagnostics | [10](10.md) | Xenon2-4n9.12.3 |
| Q89 | Review production dependencies proportionately | [10](10.md) | Xenon2-4n9.12.5 |
| Q90 | Trace source and unsigned inputs to artifacts | [10](10.md) | Xenon2-4n9.12.5 |
| Q91 | Guard released versions from reuse | [10](10.md) | Xenon2-4n9.12.2 |
| Q92 | Separate packaging, signing and publication | [10](10.md) | Xenon2-4n9.12.1 |
| Q93 | Keep one authoritative reference per audience | [10](10.md) | Xenon2-4n9.11 |
| Q94 | Generate or verify factual tables | [06](06.md) | Xenon2-4n9.11.3 |
| Q95 | Preserve rationale and retirement tests for workarounds | [09](09.md) | Xenon2-4n9.10.1 |
| Q96 | Keep hand formatting and domain vocabulary | [06](06.md) | Xenon2-4n9.11.2 |
| Q97 | Use provisional release milestones | [10](10.md) | Xenon2-4n9 |
| Q98 | Defer major new features during migration | [06](06.md) | Xenon2-7nl.39 |
| Q99 | Retain existing technical debt and evidence | [10](10.md) | Xenon2-4n9 |
| Q100 | Assess engineering exit criteria | [10](10.md) | Xenon2-4n9.12.6 |
| Q101 | Isolate every checkout and build | [10](10.md) | Xenon2-4n9.12.4 |
| Q102 | Coordinate independent work and file ownership | [10](10.md) | Xenon2-4n9 |
| Q103 | Independently review sensitive changes | [10](10.md) | Xenon2-4n9.12.6 |
| Q104 | Plan and verify the backlog before implementation | [10](10.md) | Xenon2-ym1 |
