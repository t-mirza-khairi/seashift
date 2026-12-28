import type { AuthSession, UserRole } from "./api/auth";
import type { OutboxMessage } from "./types/followup";

export type DemoView = UserRole | "participant";

export interface DemoParticipantLink {
  participantName: string;
  token: string;
}

export interface ParticipantTarget {
  token: string;
  isPreview: boolean;
  links: DemoParticipantLink[];
}

export const DEFAULT_DEMO_OPTION_TOKEN = "demo-ganti-kapal";

const OPTION_LINK_PATTERN = /\/opsi\/([A-Za-z0-9_-]+)/;

export function isDemoSession(session: AuthSession | null | undefined): boolean {
  return session?.operator.is_demo === true;
}

export function extractOptionToken(body: string): string | null {
  const match = OPTION_LINK_PATTERN.exec(body);
  return match?.[1] ?? null;
}

export function collectDemoParticipantLinks(messages: OutboxMessage[]): DemoParticipantLink[] {
  const seenTokens = new Set<string>();
  const nameCounts = new Map<string, number>();
  const links: DemoParticipantLink[] = [];
  for (const message of messages) {
    const token = extractOptionToken(message.body);
    if (!token || seenTokens.has(token)) continue;
    seenTokens.add(token);
    const count = (nameCounts.get(message.participant_name) ?? 0) + 1;
    nameCounts.set(message.participant_name, count);
    const participantName = count === 1 ? message.participant_name : `${message.participant_name} (${count})`;
    links.push({ participantName, token });
  }
  return links;
}

export function resolveParticipantTarget(messages: OutboxMessage[]): ParticipantTarget {
  const links = collectDemoParticipantLinks(messages);
  if (links.length > 0) {
    return { token: links[0].token, isPreview: false, links };
  }
  return { token: DEFAULT_DEMO_OPTION_TOKEN, isPreview: true, links: [] };
}
