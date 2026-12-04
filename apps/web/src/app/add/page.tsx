import { AddLink, addMetadataFor } from "@/components/add-link";

export { viewport } from "@/components/add-link";

type Params = { url?: string | string[]; source?: string | string[] };

export async function generateMetadata({ searchParams }: { searchParams: Promise<Params> }) {
  return addMetadataFor("/add", await searchParams);
}

export default async function AddPage({ searchParams }: { searchParams: Promise<Params> }) {
  return <AddLink kind="repository" params={await searchParams} />;
}
