export type Brain = {
  id: string;
  slug: string;
  name: string;
  status: string;
  description: string;
};

export type Item = {
  id: string;
  slug: string;
  title: string;
  kind: string;
  card_type: string | null;
  status: string;
  priority: string;
  revision: number;
  summary: string;
  content: string;
  tags: string[];
  updated_at: string;
};

export type SearchHit = {
  id: string;
  slug: string;
  title: string;
  kind: string;
  status: string;
  score: number;
  snippet: string;
  summary: string;
};

export type ContextItem = {
  id: string;
  kind: string;
  title: string;
  summary: string;
  content: string;
  score: number;
  status: string;
  tags: string[];
  path: string | null;
  reason: string;
};

export type ContextPack = {
  id: string;
  brain: string;
  task: string;
  budget_tokens: number;
  estimated_tokens: number;
  over_budget: boolean;
  constraints: ContextItem[];
  knowledge: ContextItem[];
  code: ContextItem[];
  excluded: { id: string; title: string; reason: string }[];
  warnings: string[];
  created_at: string;
};

export type ContextPackInfo = {
  id: string;
  task: string;
  budget_tokens: number;
  estimated_tokens: number;
  created_at: string;
};
