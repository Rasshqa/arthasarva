export type DocType = 'RECEIPT_IMAGE' | 'WA_TRANSFER' | 'BANK_CSV' | 'BANK_XLSX';
export type DocumentStatus = 'UPLOADED' | 'PARSED' | 'FAILED';
export type AgentRunStatus = 'QUEUED' | 'RUNNING' | 'AWAITING_HUMAN' | 'COMPLETED' | 'FAILED';
export type AgentStepStatus = 'RUNNING' | 'OK' | 'ERROR';
export type ProposalType = 'NEW_ENTRY' | 'CORRECTION' | 'DUPLICATE_FLAG';
export type RiskLevel = 'LOW' | 'MEDIUM' | 'HIGH';
export type ProposalStatus = 'PENDING_REVIEW' | 'APPROVED' | 'EDITED_APPROVED' | 'REJECTED';
export type PeriodStatus = 'OPEN' | 'PENDING_CLOSE' | 'CLOSED';
export type ViewMode = 'plain' | 'accountant';
export type ThemeMode = 'dark' | 'light';

export interface BootstrapData {
    workspaceId: string;
    name: string;
    isDemo: boolean;
    periodId: string;
    periodCode: string;
    expiresAt: string | null;
    documentsCount: number;
    created: boolean;
}

export interface DocumentSummary {
    id: string;
    docType: DocType;
    status: DocumentStatus;
    sha256Hash: string;
    filename: string;
    fileUrl: string;
    extractedPayload: Record<string, unknown> | null;
    createdAt: string | null;
}

export interface AgentRunRecord {
    id: string;
    workflowRunId: string;
    goal: string;
    status: AgentRunStatus;
    planSteps: string[];
    startedAt: string | null;
    finishedAt: string | null;
    createdAt: string | null;
}

export interface AgentRunStepItem {
    id: string;
    stepIndex: number;
    toolName: string;
    inputSummary: Record<string, unknown>;
    outputSummary: Record<string, unknown>;
    latencyMs: number;
    status: AgentStepStatus;
    createdAt: string;
}

export interface AgentRunDetail {
    run: AgentRunRecord;
    steps: AgentRunStepItem[];
}

export interface ProposedLine {
    accountCode: string;
    accountName?: string | null;
    debitIdr: number;
    creditIdr: number;
}

export interface ProposalItem {
    id: string;
    agentRunId: string | null;
    sourceDocumentId: string | null;
    bankTransactionId: string | null;
    waitToken: string;
    proposalType: ProposalType;
    riskLevel: RiskLevel;
    confidenceScore: number;
    proposedLines: {
        entryDate?: string;
        memo?: string;
        lines?: ProposedLine[];
    };
    anomalyFlags: string[];
    explanationText: string;
    status: ProposalStatus;
    reviewedAt: string | null;
    createdAt: string | null;
    fileUrl: string | null;
    sourceDocument: {
        id: string;
        docType: DocType;
        extractedPayload: Record<string, unknown> | null;
        fileUrl: string | null;
    } | null;
    bankTransaction: {
        id: string;
        txDate: string;
        description: string;
        amountIdr: number;
        direction: 'INFLOW' | 'OUTFLOW';
        matchStatus: 'UNMATCHED' | 'MATCHED' | 'ANOMALY';
    } | null;
}

export interface AuditLogItem {
    id: string;
    action: string;
    entityType: string;
    entityId: string;
    beforeState: Record<string, unknown> | null;
    afterState: Record<string, unknown> | null;
    idempotencyKey: string;
    createdAt: string;
}

export interface PeriodSummary {
    id: string;
    periodCode: string;
    status: PeriodStatus;
    closedAt: string | null;
    pendingProposalsCount: number;
    highRiskPendingCount: number;
    postedEntriesCount: number;
}

export interface StatementAccountLine {
    code: string;
    name: string;
    balanceIdr: number;
}

export interface JournalEntryRecord {
    id: string;
    proposalId: string | null;
    entryDate: string;
    memo: string;
    totalDebitIdr: number;
    totalCreditIdr: number;
    postedAt: string;
    lines: ProposedLine[];
}

export interface AccountRecord {
    id: string;
    code: string;
    name: string;
    category: string;
    normalBalance: string;
}

export interface SakEmkmData {
    periodId: string;
    periodCode: string;
    periodStatus: PeriodStatus;
    incomeStatement: {
        revenues: StatementAccountLine[];
        expenses: StatementAccountLine[];
        totalRevenueIdr: number;
        totalExpenseIdr: number;
        netIncomeIdr: number;
    };
    balanceSheet: {
        assets: StatementAccountLine[];
        liabilities: StatementAccountLine[];
        equities: StatementAccountLine[];
        currentPeriodNetIncomeIdr: number;
        totalAssetsIdr: number;
        totalLiabilitiesIdr: number;
        totalEquityIdr: number;
        totalLiabilitiesAndEquityIdr: number;
    };
    calkSummary: {
        entityName: string;
        accountingStandard: string;
        reportingCurrency: string;
        periodCode: string;
        periodStatus: string;
        closedAt: string | null;
        approvedEntriesCount: number;
        notes: string[];
    };
    isBalanced: boolean;
    journalEntries: JournalEntryRecord[];
    accounts: AccountRecord[];
}
