- **Property values in the file schemas:** the schema of the property rows names every property by its ID with its
  key, type, choices and unit, so an editor completes and checks a value written by hand. `file_schemas --project`
  writes the schemas of a project with its own property definitions into its `.cache/schemas/`, and a
  `.vscode/settings.json` that gives each file its schema if the folder has none.
