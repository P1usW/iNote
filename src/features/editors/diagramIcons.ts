import {
  UserRound,
  Monitor,
  Server,
  Cloud,
  Cog,
  Clock,
  DoorOpen,
  Network,
  Globe,
  BookOpen,
  Shield,
  Database,
  Layers,
  Zap,
  Archive,
  Diamond,
} from '@lucide/vue'
import type { ComponentKind } from './diagramModel'
import type { Component } from 'vue'

export const blockIcons = {
  actor: UserRound,
  client: Monitor,
  service: Server,
  externalService: Cloud,
  worker: Cog,
  scheduler: Clock,
  apiGateway: DoorOpen,
  loadBalancer: Network,
  cdn: Globe,
  dns: BookOpen,
  firewall: Shield,
  database: Database,
  queue: Layers,
  cache: Zap,
  objectStorage: Archive,
  condition: Diamond,
} satisfies Record<ComponentKind, Component>
