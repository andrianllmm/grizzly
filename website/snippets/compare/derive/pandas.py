(employees
  .assign(bonus=lambda d:
          d.salary * 0.1)
  .query("bonus > 5000"))
