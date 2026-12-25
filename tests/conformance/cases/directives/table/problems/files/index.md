---
title: Problems
---

An address that isn't well formed, and sources that aren't declared:

@table {columns="name"}: options.json

@table {columns="name"}: data:options.json#commands

@table {columns="name"}: dta:options.json

A file that's missing, isn't JSON, or isn't named as a JSON file:

@table {columns="name"}: data:missing.json

@table {columns="name"}: data:broken.json

@table {columns="name"}: data:rows.yaml

A pointer that names nothing, or something other than an array of objects:

@table {columns="name"}: data:options.json#/commands/buld/options

@table {columns="name"}: data:options.json#/text

@table {columns="name"}: data:options.json#/mixed

A column no row has, and cells that can't be shown:

@table {columns="name, nme"}: data:options.json#/commands/build/options

@table {columns="name, nested, lists"}: data:options.json#/commands/build/options

Columns named badly:

@table {columns="name, , name", markdown=help, code=name}: data:options.json#/list

@table {columns="name", markdown=name, code=name}: data:options.json#/list

A step by position, which is advice, and the table still shows:

@table {columns="name"}: data:options.json#/groups/0
