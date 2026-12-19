import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import InstancesScreen from "../../src/screens/InstancesScreen.svelte";
import { InstanceListRules } from "../../src/components/instances/InstanceList";
import { InstanceFixtures } from "../../src/fixtures/instances";
import { dropOnListEn, dropZoneListEn } from "../../src/text/en/importReview";
import { instanceMenuEn, instancesEn } from "../../src/text/en/instances";

const instances = InstanceFixtures.instances;
const shared = { ids: [instances[0]!.id, instances[1]!.id], title: dropOnListEn.shared, detail: dropOnListEn.sharedDetail };

function show(dropTarget: typeof shared | null) {
    const { container } = render(InstancesScreen, {
        instances,
        text: instancesEn,
        menuItems: instanceMenuEn,
        dropping: true,
        dropText: dropZoneListEn,
        dropChoose: dropOnListEn.choose,
        dropTarget,
    });
    const row = (id: string) => container.querySelector(`[data-instance="${id}"] .amml-instance-row`);
    return { container, row };
}

describe("InstancesScreen drop targets", () => {
    it("every row on the target lights up and only the first shows the label", () => {
        const { row } = show(shared);

        expect(row(instances[0]!.id)).toHaveClass("amml-instance-row--target");
        expect(row(instances[1]!.id)).toHaveClass("amml-instance-row--target");
        expect(row(instances[2]!.id)).toHaveClass("amml-instance-row--dim");
        expect(screen.getAllByText(dropOnListEn.shared)).toHaveLength(1);
        expect(screen.getByText(dropOnListEn.sharedDetail)).toBeInTheDocument();
    });

    it("off the rows the choose-where zone is the target", () => {
        const { container } = show(null);

        expect(container.querySelector("[data-drop-choose]")).toHaveClass("amml-screen__choose--on");
        expect(screen.getByText(dropOnListEn.choose)).toBeInTheDocument();
        expect(screen.queryByText(dropOnListEn.shared)).toBeNull();
    });

    it("a run of target rows has one top and one bottom edge", () => {
        const ids = instances.map((instance) => instance.id);

        expect(InstanceListRules.edges(ids, 0, shared)).toEqual({ top: true, bottom: false });
        expect(InstanceListRules.edges(ids, 1, shared)).toEqual({ top: false, bottom: true });
        expect(InstanceListRules.drop(ids[2]!, true, shared)).toBe("dim");
        expect(InstanceListRules.drop(ids[2]!, false, shared)).toBeUndefined();
    });
});
