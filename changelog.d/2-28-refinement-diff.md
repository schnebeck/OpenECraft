- **Segment definitions and the refinement diff (roadmap 2.28):** segment definitions are
  library items (kind `segment_definition`) with the kind of planning object, default values
  and nested children; `create_planning_object` makes an object from one with its children.
  The command `refinement_diff` lists the planning values changed since a planned device was
  refined, with a conflict where the device's value was changed by hand;
  `apply_refinement_update` applies the others in one step. A device that is gone is reported
  by the check `preplanning` and no longer generated again. Older versions refuse a project
  that uses them.
