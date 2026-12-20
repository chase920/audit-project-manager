type FactProject = { name: string; auditPeriod?: string; dialect?: string; tags?: string[] };
type FactProfile = { name: string; employeeNo: string };
export function downloadFactConfirmation(project: FactProject, profile: FactProfile, code: string): Promise<void>;
