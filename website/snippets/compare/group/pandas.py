(employees
  .query("salary > 40000")
  .groupby("dept", as_index=False)
  .agg(total=("salary", "sum"))
  .sort_values("total",
               ascending=False))
