# Gate each Stage on the person's hours and tokens, not on months

Replaces [ADR 0005](0005-gated-go-on-monsters.md). Rusted Dawn goes ahead one **Stage** at a time, not one 60-hour month at a time. ADR 0005 committed to "two months, not 22" because a month of the person's evenings was the cost it was guarding against. Stage 1 (ADR 0005's "month 1") took about 3.3 hours of calendar time, about 6.8 hours of agent time summed over tickets, and about 0.3 hours of the person's time ([month-end note](../month-1/month-end.md)). Calendar time is not the constraint. The person's attention and the token cost are.

Decided while grilling the month-end note on 2026-11-28.

## The budget

- **Each Stage has two limits:** the person's hours (reading and deciding) and tokens. Calendar time and agent time are logged but never used as a limit.
- **Tokens are measured, not estimated.** A ticket logs only the harness's own counts. Where none exists the field stays empty, so the gap shows.
- **The person's hours have a floor, so their rate means something.** On every ticket, the person reads every change to a context's `INTERFACE.md` and settles every escalation. A ticket with neither has no floor. Stage 1's 0.3 h was mostly too little review: the person's later review of the Monsters interface against BN changed 19 things in it.

## Triggers back to go/no-go

- **At every Stage's end:** a result the person can see, and a recorded go or no-go on the next Stage. Not wanting the next Stage is a recorded no-go.
- **Human time:** the person's hours per k lines, extrapolated to the whole Engine, put the human time above the [estimate](../estimate.md)'s range.
- **The oracle doesn't hold:** more than 3 times in one Stage, a defect escaped replay and the mutation gate, or the person had to read a function body to settle an escalation.
- **Token cost:** measured tokens per easy-equivalent k line, extrapolated to the whole Engine, need more than the person's current subscription tier.

## Considered options

- **Keep months.** A two-month commitment protects nothing when a month's work takes an afternoon. It also hides the token cost, which is the one that grows.
- **Budget the person's hours only, as ADR 0005 did.** Those hours come out close to zero unless the person chooses to spend them, so on their own they can't tell good work from unread work.
- **No review floor.** The rate would then measure how little the person looked, and the human-time trigger could never fire.

## Consequences

- **Stage 2 is the Monsters rewrite behind the oracle**, ADR 0005's "month 2". Its measured rates are the first real gate.
- **ADR 0005's port-order decisions still hold:** Monsters first, Reality bubble stubbed behind Ports for the gate, and a separate go/no-go for the Frontend once the headless Engine is done.
- **Stage 1's documents keep their names** (`docs/month-1/`, "Month 1" in issue titles) as history. New work says "Stage".
- **The estimate's person-month figures** are read as person hours at the old 60 h a month. They are no longer a calendar.
