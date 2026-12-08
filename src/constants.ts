// Public documentation site. Not the Synaplan instance URL (that comes from
// pairing) — this is the fixed docs host, safe to hardcode.
export const DOCS_BASE = 'https://docs.synaplan.com'

export const DOCS = {
  overview: `${DOCS_BASE}/desktop`,
  skills: `${DOCS_BASE}/desktop-skills`,
  folders: `${DOCS_BASE}/desktop-folders`,
  tools: `${DOCS_BASE}/desktop-tools`,
} as const

/**
 * The hosted Synaplan service. The first-run screen offers it so a new person
 * does not have to type an address; "Use another server" replaces it. The
 * address the app works with afterwards is always the one pairing returned.
 */
export const HOSTED_SERVER = 'https://web.synaplan.com'

/** Where a person chooses a plan, relative to the address they connect to. */
export const PLANS_PATH = '/subscription'

/** Public Agent Skills catalog (not a marketplace, not Agent37). */
export const FIND_SKILLS_URL = 'https://agentskills.io'
