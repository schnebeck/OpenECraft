- **Rights per operation:** every command of the editor, the command line and MCP runs under the rights of the user on
  the open project. A change of a page needs *Edit pages*, a change of project data *Edit project data*, and five new
  rights per function (*Edit the library*, *Edit parts*, *Generate*, *Release*, *Export*) guard the commands of their
  area; a refused step leaves the project as it was. Projects opened from a file keep every right (roadmap 4.11).
- **Rights in the editor and on the command line:** the editor takes the rights of a shared project from the project
  server, checks its direct edits as well and greys out the commands whose right is missing, with the reason in their
  tooltip. Everything that leaves a project (exports, prints, copies, share links, uploads) needs *Export*.
  `openecraft-cli --as-role viewer` (also for `mcp`) runs with the rights of a role, and `--project-server` or the MCP
  tool `open_shared_project` opens a shared project with the rights the server grants, without sending changes back.
