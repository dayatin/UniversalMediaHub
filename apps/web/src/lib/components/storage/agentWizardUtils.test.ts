import { describe, it, expect } from 'vitest';
import {
	buildAgentConnectUri,
	buildAgentOnboardingCommands,
	formatPairingCountdown,
	sanitizeCliArg
} from './agentWizardUtils';

describe('agentWizardUtils', () => {
	it('builds canonical umh://agent-enroll QR connect URI with XXXX-XXXX code and fingerprint', () => {
		const uri = buildAgentConnectUri(
			{
				pair_code: 'ABCD-2345',
				hub_endpoint_url: 'https://hub.tail393c57.ts.net/',
				hub_visual_fingerprint: 'UMH-DEV-AAAA-BBBB-CCCC'
			},
			'Office NAS'
		);

		expect(uri).toContain('umh://agent-enroll?');
		expect(uri).toContain('hub=https%3A%2F%2Fhub.tail393c57.ts.net');
		expect(uri).toContain('code=ABCD-2345');
		expect(uri).toContain('fp=UMH-DEV-AAAA-BBBB-CCCC');
		expect(uri).toContain('name=Office+NAS');
	});

	it('generates PowerShell, Bash, and Docker 1-line commands pre-populated with pair code', () => {
		const cmds = buildAgentOnboardingCommands({
			hubUrl: 'https://hub.tail393c57.ts.net/',
			pairCode: 'WXYZ-6789',
			watchDir: '/mnt/photos',
			nodeName: 'MediaBox',
			useTailscaleMtls: true
		});

		expect(cmds.powershell).toContain("-HubUrl 'https://hub.tail393c57.ts.net'");
		expect(cmds.powershell).toContain("-PairCode 'WXYZ-6789'");
		expect(cmds.powershell).toContain("-WatchDir '/mnt/photos'");
		expect(cmds.powershell).toContain('-TailscaleMtls');

		expect(cmds.bash).toContain("--hub 'https://hub.tail393c57.ts.net'");
		expect(cmds.bash).toContain("--code 'WXYZ-6789'");
		expect(cmds.bash).toContain("--watch '/mnt/photos'");
		expect(cmds.bash).toContain('--tailscale-mtls');

		expect(cmds.docker).toContain("UMH_ROLE=StorageAgent");
		expect(cmds.docker).toContain("UMH_HUB_URL='https://hub.tail393c57.ts.net'");
		expect(cmds.docker).toContain("UMH_AGENT_PAIR_CODE='WXYZ-6789'");
		expect(cmds.docker).toContain('UMH_AGENT_TAILSCALE_MTLS=true');
	});

	it('sanitizes shell metacharacters and formats 5-minute countdown safely', () => {
		expect(sanitizeCliArg('foo`whoami`;rm -rf /')).toBe('foowhoamirm -rf /');
		expect(formatPairingCountdown(1_750_000_300, 1_750_000_000)).toBe('05:00');
		expect(formatPairingCountdown(1_750_000_300, 1_750_000_245)).toBe('00:55');
		expect(formatPairingCountdown(1_750_000_300, 1_750_000_400)).toBe('00:00');
	});
});
