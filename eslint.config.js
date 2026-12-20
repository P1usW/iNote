import js from '@eslint/js'
import stylistic from '@stylistic/eslint-plugin'
import { defineConfig, globalIgnores } from 'eslint/config'
import prettier from 'eslint-config-prettier/flat'
import vue from 'eslint-plugin-vue'
import globals from 'globals'
import ts from 'typescript-eslint'
import vueParser from 'vue-eslint-parser'

export default defineConfig([
  globalIgnores([
    '.local-tools/',
    'dist/',
    'site/',
    'src-tauri/target/',
    'src-tauri/gen/',
  ]),
  {
    files: ['**/*.{js,mjs,cjs,ts,mts,cts,vue}'],
    extends: [js.configs.recommended],
  },
  {
    files: ['**/*.{ts,mts,cts,vue}'],
    extends: [ts.configs.recommended],
  },
  vue.configs['flat/essential'],
  {
    files: ['src/**/*.{js,ts,vue}', 'landing/**/*.js'],
    languageOptions: { globals: globals.browser },
  },
  {
    files: ['*.config.{js,ts}'],
    languageOptions: { globals: globals.node },
  },
  prettier,
  {
    plugins: { '@stylistic': stylistic },
    rules: {
      curly: ['error', 'all'],
      'no-void': 'error',
      'one-var': ['error', 'never'],
      '@stylistic/brace-style': ['error', '1tbs', { allowSingleLine: false }],
      '@stylistic/padding-line-between-statements': [
        'error',
        { blankLine: 'always', prev: 'import', next: '*' },
        { blankLine: 'any', prev: 'import', next: 'import' },
        { blankLine: 'always', prev: ['const', 'let'], next: '*' },
        { blankLine: 'any', prev: ['const', 'let'], next: ['const', 'let'] },
        {
          blankLine: 'always',
          prev: '*',
          next: ['function', 'if', 'for', 'while', 'do', 'switch', 'try', 'return'],
        },
        { blankLine: 'always', prev: 'block-like', next: '*' },
      ],
    },
  },
  {
    files: ['**/*.vue'],
    languageOptions: { parser: vueParser, parserOptions: { parser: ts.parser } },
    rules: {
      'vue/multi-word-component-names': [
        'error',
        { ignores: ['Button', 'Input', 'Switch', 'Tabs', 'Dialog', 'Select'] },
      ],
      'vue/padding-line-between-blocks': ['error', 'always'],
      'vue/brace-style': ['error', '1tbs', { allowSingleLine: false }],
      'vue/no-restricted-syntax': [
        'error',
        "UnaryExpression[operator='void']",
        'IfStatement > :not(BlockStatement).consequent',
        'IfStatement > :not(BlockStatement):not(IfStatement).alternate',
        ':matches(ForStatement, ForInStatement, ForOfStatement, WhileStatement, DoWhileStatement) > :not(BlockStatement).body',
      ],
    },
  },
])
