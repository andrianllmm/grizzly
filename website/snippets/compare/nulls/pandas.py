(orders
  .fillna({"qty": 0})
  .assign(revenue=lambda d:
          d.qty * d.price))
