Literal cells, the default, with a header for the key:

@table {columns="name: Option, max, values"}: data:options.json#/commands/build/options

A number as the file writes it, and a key a row lacks as an empty cell:

@table {columns="max, name"}: data:options.json#/commands/build/options

A list of plain values joined with commas, leaving out `null`:

@table {columns="values"}: data:options.json#/commands/build/options

A column read as Markdown, with phrases:

@table {columns="help: What it does, name", markdown=help}: data:options.json#/commands/build/options

A column written as code, one code span for each item of a list, with a row that lacks the key:

@table {columns="default: Default, name, values", code=default|name|values}: data:options.json#/commands/build/options

The same column as literal text, which shows Markdown as it's written:

@table {columns="help"}: data:options.json#/commands/build/options
