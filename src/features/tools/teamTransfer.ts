import { shallowRef } from 'vue'

export const incomingTeams = shallowRef<{ profile: string; groups: string[][] }>()
