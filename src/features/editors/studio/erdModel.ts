export type Dialect = 'MySQL' | 'SQLite' | 'Postgresql'
export function field(name: string, type = 'TEXT') {
  return {
    id: crypto.randomUUID() as string,
    name,
    type,
    comment: '',
    pk: false,
    required: false,
    unique: false,
    index: false,
    default: '',
    ref: '',
    refGroup: '',
    refOrder: 0,
    cardinality: 'N:1',
  }
}

export type Field = ReturnType<typeof field>
export function table(n: number, name = 'table_' + (n + 1)) {
  return {
    id: crypto.randomUUID() as string,
    name,
    x: 44 + (n % 3) * 350,
    y: 44 + Math.floor(n / 3) * 325,
    comment: '',
    fields: [{ ...field('id', 'INTEGER'), pk: true, required: true }],
  }
}

export type Entity = ReturnType<typeof table>
export type Schema = { version: 1; dialect: Dialect; tables: Entity[] }
export function generate(schema: Schema) {
  const char = schema.dialect === 'MySQL' ? String.fromCharCode(96) : '"'
  const quote = (s: string) => char + s.replaceAll(char, char + char) + char
  const indexes: string[] = []
  const comments = (v: string) => (v ? '-- ' + v.replace(/[\r\n]/g, ' ') + '\n' : '')

  return schema.tables
    .map((t) => {
      const keys = t.fields.filter((f) => f.pk)
      const entries = t.fields.map(
        (f) =>
          comments(f.comment) +
          quote(f.name) +
          ' ' +
          f.type +
          (f.required ? ' NOT NULL' : '') +
          (f.unique ? ' UNIQUE' : '') +
          (f.default.trim() ? ' DEFAULT ' + f.default : ''),
      )

      if (keys.length) {
        entries.push('PRIMARY KEY (' + keys.map((f) => quote(f.name)).join(', ') + ')')
      }

      const references = new Map<
        string,
        { target: Entity; pairs: { source: Field; foreign: Field }[] }
      >()

      for (const f of t.fields) {
        const target = schema.tables.find((t) => t.fields.some((k) => k.id === f.ref))
        const foreign = target?.fields.find((k) => k.id === f.ref)

        if (target && foreign) {
          const key = JSON.stringify([
            target.id,
            f.refGroup || '',
            f.refGroup ? '' : f.id,
          ])
          const group = references.get(key) ?? { target, pairs: [] }

          group.pairs.push({ source: f, foreign })
          references.set(key, group)
        }

        if (f.index) {
          indexes.push(
            'CREATE INDEX ' +
              quote('ix_' + t.name + '_' + f.name) +
              ' ON ' +
              quote(t.name) +
              ' (' +
              quote(f.name) +
              ');',
          )
        }
      }

      for (const { target, pairs } of references.values()) {
        // The constraint may list columns in a different order than their declaration.
        pairs.sort((a, b) => (a.source.refOrder ?? 0) - (b.source.refOrder ?? 0))
        const from = pairs.map(({ source }) => quote(source.name)).join(', ')
        const to = pairs.map(({ foreign }) => quote(foreign.name)).join(', ')

        entries.push(
          'FOREIGN KEY (' + from + ') REFERENCES ' + quote(target.name) + ' (' + to + ')',
        )
      }

      return (
        comments(t.comment) +
        'CREATE TABLE ' +
        quote(t.name) +
        ' (\n  ' +
        entries.join(',\n  ') +
        '\n);'
      )
    })
    .concat(indexes)
    .join('\n\n')
}

type ColumnRef = { column: string | { expr: { value: string } } }
type Definition = {
  resource: string
  column: ColumnRef
  definition: { dataType: string; length?: number; scale?: number } & ColumnRef[]
  primary_key?: string
  nullable?: { type: string }
  default_val?: { value: unknown }
  unique?: string
  constraint_type?: string
  reference_definition?: { table: { table: string }[]; definition: ColumnRef[] }
  auto_increment?: string
}
type Statement = {
  type: string
  keyword: string
  table: { table: string }[] | { table: string }
  create_definitions?: Definition[]
  index_columns?: ColumnRef[]
}
const col = (c: ColumnRef) =>
  typeof c.column === 'string' ? c.column : c.column.expr.value

export async function parseDDL(sql: string, dialect: Dialect) {
  const library =
    dialect === 'MySQL'
      ? await import('node-sql-parser/build/mysql.js')
      : dialect === 'SQLite'
        ? await import('node-sql-parser/build/sqlite.js')
        : await import('node-sql-parser/build/postgresql.js')
  // Node exposes this CommonJS dependency under default. Vite also exposes named exports.
  const Parser = library.Parser ?? library.default.Parser
  const parser = new Parser()
  const tree = parser.astify(sql, { database: dialect })
  const statements = (Array.isArray(tree) ? tree : [tree]) as unknown as Statement[]
  const tables: Entity[] = []
  const warnings: string[] = []
  const refs: { field: Field; table: string; column: string }[] = []

  for (const s of statements) {
    if (s.type === 'create' && s.keyword === 'index') {
      continue
    }

    if (
      s.type !== 'create' ||
      s.keyword !== 'table' ||
      !Array.isArray(s.table) ||
      !s.create_definitions
    ) {
      warnings.push([s.type, s.keyword].join(' '))
      continue
    }

    const entity = table(tables.length, s.table[0].table)
    const defs = s.create_definitions

    entity.fields = defs
      .filter((d) => d.resource === 'column')
      .map((d) => {
        const type = d.definition
        const f = field(
          col(d.column),
          type.dataType +
            (type.length
              ? '(' +
                type.length +
                (type.scale !== undefined ? ',' + type.scale : '') +
                ')'
              : ''),
        )

        f.pk = !!d.primary_key
        f.required = d.nullable?.type.toLowerCase() === 'not null'
        f.unique = !!d.unique

        if (d.default_val) {
          f.default = parser.exprToSQL(d.default_val.value, { database: dialect })
        }

        if (d.auto_increment) {
          warnings.push(f.name + ' AUTO_INCREMENT')
        }

        return f
      })

    let group = 0

    for (const def of defs) {
      const names =
        def.resource === 'column'
          ? [col(def.column)]
          : Array.isArray(def.definition)
            ? def.definition.map(col)
            : []
      const kind = def.constraint_type?.toUpperCase() ?? ''
      const ref = def.reference_definition
      const refGroup = ref && names.length > 1 ? 'FK_' + ++group : ''

      if (ref && ref.definition?.length !== names.length) {
        warnings.push('FOREIGN KEY ' + names.join(', '))
        continue
      }

      if (
        def.resource !== 'column' &&
        !['PRIMARY KEY', 'FOREIGN KEY', 'UNIQUE'].includes(kind)
      ) {
        warnings.push(kind || def.resource)
      }

      for (const [i, name] of names.entries()) {
        const f = entity.fields.find((a) => a.name === name)

        if (!f) {
          warnings.push(name)
          continue
        }

        if (kind === 'PRIMARY KEY') {
          f.pk = true
        }

        if (kind === 'UNIQUE' && names.length === 1) {
          f.unique = true
        }

        if (kind === 'UNIQUE' && names.length > 1) {
          warnings.push('UNIQUE ' + names.join(', '))
        }

        if (ref?.definition[i]) {
          f.refGroup = refGroup
          f.refOrder = i
          refs.push({
            field: f,
            table: ref.table[0].table,
            column: col(ref.definition[i]),
          })
        }
      }
    }

    tables.push(entity)
  }

  for (const r of refs) {
    const target = tables
      .find((t) => t.name === r.table)
      ?.fields.find((f) => f.name === r.column)

    if (target && target !== r.field && !r.field.ref) {
      r.field.ref = target.id
    } else {
      warnings.push(r.table + '.' + r.column)
    }
  }

  for (const s of statements.filter(
    (a) => a.type === 'create' && a.keyword === 'index',
  )) {
    const key = Array.isArray(s.table) ? s.table[0].table : s.table.table
    const c = s.index_columns
    const f =
      c?.length === 1
        ? tables.find((t) => t.name === key)?.fields.find((f) => f.name === col(c[0]))
        : undefined

    if (f) {
      f.index = true
    } else {
      warnings.push('INDEX ' + key)
    }
  }

  return { tables, warnings }
}
