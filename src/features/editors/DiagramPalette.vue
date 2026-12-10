<script setup lang="ts">
import {
  DropdownMenuRoot,
  DropdownMenuTrigger,
  DropdownMenuPortal,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuLabel,
  DropdownMenuItem,
} from 'reka-ui'
import { Plus } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import { Button } from '@/components/ui/button'
import { palette, type ComponentKind } from './diagramModel'
import { blockIcons } from './diagramIcons'

const emit = defineEmits<{ add: [kind: ComponentKind] }>()
const { t } = useI18n()
</script>

<template>
  <DropdownMenuRoot>
    <DropdownMenuTrigger as-child>
      <Button size="sm" variant="outline">
        <Plus />
        {{ t('addBlock') }}
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuPortal>
      <DropdownMenuContent class="diagram-palette" align="start" :side-offset="5">
        <DropdownMenuGroup v-for="(kinds, section) in palette" :key="section">
          <DropdownMenuLabel class="diagram-palette-label">
            {{ t(section) }}
          </DropdownMenuLabel>
          <DropdownMenuItem
            v-for="kind in kinds"
            :key="kind"
            class="diagram-palette-item"
            @select="emit('add', kind)"
          >
            <component :is="blockIcons[kind]" />
            {{ t(kind) }}
          </DropdownMenuItem>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenuPortal>
  </DropdownMenuRoot>
</template>
