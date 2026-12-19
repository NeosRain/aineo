type Eligibility = { reason?: string | null; migrated_from?: string | null };

export function migrationButton(plan: Eligibility) {
  const action = plan.migrated_from ? "restore" : "migrate";
  return plan.reason ? { action, disabled: true, title: plan.reason } : { action, disabled: false };
}

export type MigrationPlan = Eligibility & {
  from: string; to: string; needs_admin: boolean; remove_needs_admin: boolean;
  shortcuts: string[]; tasks: [string, string][]; run_keys: string[]; com: { dll: string }[];
};
